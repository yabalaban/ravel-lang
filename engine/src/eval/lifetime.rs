//! Closures and recursive declarations can point back into the scope that owns
//! them. Keep weak handles to captured frames so a completed run releases its
//! entire object graph, including on a failed run.
use super::*;
use std::{cell::Cell, collections::HashMap, rc::Weak};

#[derive(Default)]
pub(super) struct ScopeHeap(RefCell<HashMap<*const Frame, Weak<Frame>>>);
#[derive(Default)]
pub(super) struct Lifetime {
    owner: Weak<ScopeHeap>,
    registered: Cell<bool>,
}

impl Drop for ScopeHeap {
    fn drop(&mut self) {
        for weak in self.0.get_mut().values() {
            if let Some(frame) = weak.upgrade() {
                frame.names.borrow_mut().clear();
                frame.methods.borrow_mut().clear();
            }
        }
    }
}
impl Drop for Frame {
    fn drop(&mut self) {
        if self.lifetime.registered.get() {
            if let Some(heap) = self.lifetime.owner.upgrade() {
                heap.0.borrow_mut().remove(&(self as *const Frame));
            }
        }
    }
}
impl Env {
    pub(super) fn root(heap: &Rc<ScopeHeap>) -> Self {
        let mut frame = Frame::default();
        frame.lifetime.owner = Rc::downgrade(heap);
        frame.fixed.set(true);
        Self(Rc::new(frame))
    }
    pub(super) fn nested(&self) -> Self {
        let mut frame = Frame::default();
        frame.lifetime.owner = self.0.lifetime.owner.clone();
        frame.parent = Some(self.clone());
        Self(Rc::new(frame))
    }
    pub(super) fn snapshot(&self) -> Self {
        if self.0.fixed.get() {
            return self.clone();
        }
        let mut frame = Frame::default();
        frame.fixed.set(true);
        frame.lifetime.owner = self.0.lifetime.owner.clone();
        frame.parent = self.0.parent.as_ref().map(Self::snapshot);
        // Generated loop and collection state belongs to its enclosing block.
        // Capturing a builder from a yielded closure would retain the result list.
        frame.names.get_mut().extend(
            self.0
                .names
                .borrow()
                .iter()
                .filter(|(key, _)| key.as_str() != COLLECTOR && !key.starts_with("@result/"))
                .map(|(key, binding)| (key.clone(), binding.clone())),
        );
        *frame.types.get_mut() = self.0.types.borrow().clone();
        *frame.methods.get_mut() = self.0.methods.borrow().clone();
        Self(Rc::new(frame))
    }
    pub(super) fn capture(&self) -> Self {
        let env = self.snapshot();
        env.register();
        env
    }
    fn register(&self) {
        if !self.0.lifetime.registered.replace(true) {
            // A captured function can be retained by a binding in an outer
            // lexical snapshot even when the captured leaf owns no bindings.
            if let Some(parent) = &self.0.parent {
                parent.register();
            }

            if let Some(heap) = self.0.lifetime.owner.upgrade() {
                heap.0
                    .borrow_mut()
                    .insert(Rc::as_ptr(&self.0), Rc::downgrade(&self.0));
            }
        }
    }
    // A closure used only by its own block does not need to survive to the end
    // of a long-running loop. Count direct, exclusively owned backreferences.
    // An escaped closure or cell makes the test conservative.
    pub(super) fn release_local_cycle(&self) {
        if !self.0.lifetime.registered.get() {
            return;
        }
        let mut private = 0;
        for binding in self.0.names.borrow().values() {
            if Rc::strong_count(&binding.cell) != 1 {
                continue;
            }
            match &*binding.cell.borrow() {
                Value::Fn(f) if Rc::ptr_eq(&f.env.0, &self.0) && Rc::strong_count(f) == 1 => {
                    private += 1
                }
                Value::Grammar(g)
                    if matches!(&g.body, GrammarBody::Rules(_, env) if Rc::ptr_eq(&env.0, &self.0))
                        && Rc::strong_count(g) == 1 =>
                {
                    private += 1
                }
                _ => {}
            }
        }
        if private != 0 && Rc::strong_count(&self.0) == 1 + private {
            self.0.names.borrow_mut().clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parent_binding_cannot_keep_the_captured_child_alive_after_the_run() {
        let heap = Rc::new(ScopeHeap::default());
        let parent = Env::root(&heap).child();
        let cell = parent.reserve("next", false, true);
        let captured = parent.child().capture();
        let leaf = Rc::downgrade(&captured.0);
        let outer = Rc::downgrade(&captured.0.parent.as_ref().unwrap().0);
        *cell.cell.borrow_mut() = Value::Fn(Rc::new(Function {
            env: captured,
            body: FunctionBody::Lambda(vec![], vec![]),
            path: "main.rl".into(),
        }));
        drop(cell);
        drop(parent);
        assert!(leaf.upgrade().is_some());
        drop(heap);
        assert!(leaf.upgrade().is_none());
        assert!(outer.upgrade().is_none());
    }
    #[test]
    fn recursive_scopes_are_released_when_the_run_ends() {
        let heap = Rc::new(ScopeHeap::default());
        let frame = Env::root(&heap);
        let handle = Rc::downgrade(&frame.0);
        frame.bind(
            "recursive",
            Value::Fn(Rc::new(Function {
                body: FunctionBody::Lambda(vec![], vec![]),
                env: frame.capture(),
                path: "module.rl".into(),
            })),
            false,
        );
        drop(frame);
        assert!(handle.upgrade().is_some());
        drop(heap);
        assert!(handle.upgrade().is_none());
    }
}
