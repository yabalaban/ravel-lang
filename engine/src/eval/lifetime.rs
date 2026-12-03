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
    pub fn child(&self) -> Self {
        let mut frame = Frame::default();
        frame.lifetime.owner = self.0.lifetime.owner.clone();
        frame.parent = Some(self.clone());
        Self(Rc::new(frame))
    }
    pub(super) fn belongs_to(&self, heap: &Rc<ScopeHeap>) -> bool {
        self.0.lifetime.owner.as_ptr() == Rc::as_ptr(heap)
    }
    pub(super) fn snapshot(&self) -> Self {
        if self.0.fixed.get() {
            return self.clone();
        }
        let parent = self.0.parent.as_ref().map(Self::snapshot);
        // Local installs invalidate this cache. A parent can change independently.
        if let Some(old) = self.0.snapshot.borrow().upgrade() {
            let identity = |env: &Env| Rc::as_ptr(&env.0);
            if old.parent.as_ref().map(identity) == parent.as_ref().map(identity) {
                return Self(old);
            }
        }
        // Never let a yielded closure retain its own collection builder.
        let names = self.0.names.borrow();
        let visible = names
            .iter()
            .filter(|(k, _)| k.as_str() != COLLECTOR && !k.starts_with("@result/"));
        let bindings = visible
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect::<BTreeMap<_, _>>();
        if bindings.is_empty() {
            if let Some(parent) = parent {
                return parent;
            }
        }
        let mut frame = Frame::default();
        frame.fixed.set(true);
        frame.lifetime.owner = self.0.lifetime.owner.clone();
        frame.parent = parent;
        *frame.names.get_mut() = bindings;
        let frame = Rc::new(frame);
        *self.0.snapshot.borrow_mut() = Rc::downgrade(&frame);
        Self(frame)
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
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_sharing_tracks_bindings_not_values() {
        let heap = Rc::new(ScopeHeap::default());
        let parent = Env::root(&heap).child();
        parent.bind("x", Value::Bool(false), true);
        let child = parent.child();
        child.bind("y", Value::Unit, false);
        let first = child.capture();
        let cell = parent.lookup("x").unwrap().cell;
        *cell.borrow_mut() = Value::Bool(true);
        assert!(Rc::ptr_eq(&first.0, &child.capture().0));
        assert!(matches!(first.get("x"), Some(Value::Bool(true))));
        parent.bind("x", Value::Bool(false), false);
        let second = child.capture();
        assert!(matches!(first.get("x"), Some(Value::Bool(true))));
        assert!(matches!(second.get("x"), Some(Value::Bool(false))));
        child.bind("x", Value::Unit, false);
        let third = child.capture();
        assert!(matches!(third.get("x"), Some(Value::Unit)));
        assert!(matches!(second.get("x"), Some(Value::Bool(false))));
        let weak = Rc::downgrade(&third.0);
        drop(third);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn generated_builders_do_not_escape_through_empty_capture_frames() {
        let heap = Rc::new(ScopeHeap::default());
        let root = Env::root(&heap);
        let child = root.child();
        child.bind(COLLECTOR, Value::Unit, true);
        child.bind("@result/3", Value::Unit, true);
        assert!(Rc::ptr_eq(&root.0, &child.capture().0));
        child.bind("item", Value::Unit, false);
        let captured = child.capture();
        assert!(captured.get("item").is_some());
        assert!(captured.get(COLLECTOR).is_none());
        assert!(captured.get("@result/3").is_none());
    }

    #[test]
    fn parent_binding_cannot_keep_the_captured_child_alive_after_the_run() {
        let heap = Rc::new(ScopeHeap::default());
        let parent = Env::root(&heap).child();
        parent.reserve("next", false, &parent);
        let cell = parent.lookup("next").unwrap();
        let child = parent.child();
        child.bind("local", Value::Unit, false);
        let captured = child.capture();
        drop(child);
        let leaf = Rc::downgrade(&captured.0);
        let outer = Rc::downgrade(&captured.0.parent.as_ref().unwrap().0);
        *cell.cell.borrow_mut() = Value::Fn(Rc::new(Function {
            env: captured,
            code: 0,
            defaults: RefCell::new(BTreeMap::new()),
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
                code: 0,
                defaults: RefCell::new(BTreeMap::new()),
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
