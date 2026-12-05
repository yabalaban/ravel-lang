use super::*;
use crate::ArgumentSource;
use crate::Intrinsic as I;
impl Cx<'_> {
    pub(super) fn literal_type(&self, l: &Lit, site: Range) -> Result<Y> {
        Ok(match l {
            Lit::Unit => atom("Unit"),
            Lit::Int(_) => atom("Int"),
            Lit::Char(_) => atom("Char"),
            Lit::Text(_) => self.text_type(site)?,
            Lit::Bool(_) => atom("Bool"),
        })
    }
    pub(super) fn origin(&self, e: &Expr) -> Option<Id> {
        match &e.kind {
            E::Name(n) if n.starts_with(|c: char| c.is_ascii_uppercase()) => Some(0),
            E::Name(n) => self.find(n).and_then(|b| b.effect),
            _ => self.origins.get(&(self.path.clone(), e.span)).copied(),
        }
    }
    pub(super) fn read(&mut self, n: &str, s: Range) -> Result<Y> {
        let b = self
            .find(n)
            .ok_or_else(|| self.error(s, "type", format!("unknown value {n}")))?;
        if b.intrinsic.is_some() {
            return Err(self.error(
                s,
                "type",
                "an intrinsic requires a direct core call",
            ));
        }
        self.ready(b.effect)?;
        let b = self.find(n).unwrap().clone();
        if b.mutable && b.owner != self.current {
            if let Some(c) = self.current {
                self.effects[c].capture = true;
            }
        }
        Ok(self.instance(&b, s))
    }
    fn call_type(&mut self, t: &Y, args: &[Y], span: Range) -> Result<Y> {
        let out = self.fresh();
        let diverges = |ty: &Y| matches!(ty, Y::Fn(_, result, _) if **result == Y::Never);
        if args.iter().any(|arg| diverges(&self.norm(arg))) {
            self.solve()?;
        }
        let expected = match self.norm(t) {
            Y::Fn(inputs, _, _) => inputs,
            _ => Vec::new(),
        };
        let supplied = args.iter().enumerate().map(|(slot, arg)| {
            let arg = self.norm(arg);
            // Widen a diverging callback only against a known return type.
            // Unconstrained operations such as map still infer Never.
            match (arg, expected.get(slot)) {
                (Y::Fn(params, result, contract), Some(Y::Fn(_, wanted, _)))
                    if *result == Y::Never && !matches!(**wanted, Y::Var(_)) =>
                {
                    Y::Fn(params, wanted.clone(), contract)
                }
                (arg, _) => arg,
            }
        }).collect();
        self.unify(span, t, &fun(supplied, out.clone()))?;
        Ok(out)
    }
    pub(super) fn write_target(&mut self, e: &Expr) -> Result<()> {
        match &e.kind {
            E::Name(n) => {
                let b = self
                    .find(n)
                    .ok_or_else(|| self.error(e.span, "type", format!("unknown binding {n}")))?;
                if !b.mutable {
                    return Err(self.error(
                        e.span,
                        "type",
                        format!("cannot write through immutable binding {n}"),
                    ));
                }
                self.note_write(b.owner);
            }
            E::Field(receiver, name) => {
                self.write_target(receiver)?;
                let object = self.expr(receiver)?;
                let field = self.fresh();
                self.require(
                    e.span,
                    Check::WritableField(name.clone()),
                    vec![object, field],
                );
            }
            E::Index(receiver, key, _) => {
                self.write_target(receiver)?;
                let types = self.index_types[&(self.path.clone(), e.span)].clone();
                let effect = self
                    .operation_effect(vec![self.origin(receiver), self.origin(key), None], e.span);
                self.require(e.span, Check::WritableIndex(effect), types);
            }
            _ => {
                return Err(self.error(
                    e.span,
                    "type",
                    "mutable operation requires a writable place",
                ))
            }
        }
        Ok(())
    }
    // Instantiation is restricted to the trusted runtime module.
    pub(super) fn intrinsic_signature(&mut self, n: I, s: Range) -> Result<Y> {
        if matches!(
            n,
            I::SliceText
                | I::SplitRegion
                | I::AfterLiteral
                | I::RejectRegion
                | I::Recognize
                | I::PrintLine
                | I::Fail
        ) {
            self.text_type(s)?;
        }
        let element = self.fresh();
        let input = || atom(crate::PATTERN_INPUT);
        let int = || atom("Int");
        let text = || atom(TEXT_TYPE);
        let signature = match n {
            I::Condition => {
                self.require(s, Check::Condition, vec![element.clone()]);
                fun(vec![element], atom("Bool"))
            }
            I::Len => {
                self.require(s, Check::Size, vec![element.clone()]);
                fun(vec![element], int())
            }
            I::SliceText => fun(vec![text(), int(), int()], text()),
            I::MatchRegion => fun(
                vec![input(), pattern_driver(element.clone()), int(), int()],
                element,
            ),
            I::MatchStep | I::Recognize => {
                let wrapped = self.fresh();
                let subject = if n == I::Recognize { text() } else { input() };
                let mut args = vec![subject, pattern_driver(element.clone()), int()];
                if n == I::MatchStep {
                    args.push(int());
                }
                args.extend([
                    atom("Bool"),
                    fun(vec![element], wrapped.clone()),
                    wrapped.clone(),
                ]);
                fun(args, pair(int(), wrapped))
            }
            I::SplitRegion => fun(
                vec![input(), int(), int(), text(), text(), text()],
                Y::Tuple(vec![int(), int(), int()]),
            ),
            I::AfterLiteral => fun(vec![input(), int(), int(), text()], int()),
            I::RejectRegion => fun(vec![input(), int(), text()], Y::Never),
            I::Cursor => {
                let source = self.fresh();
                let result = self.fresh();
                self.require(s, Check::StorageIter, vec![source.clone(), element.clone()]);
                fun(
                    vec![source, fun(vec![element], result.clone()), result.clone()],
                    fun(vec![], result),
                )
            }
            I::PrintLine => fun(vec![text()], atom("Unit")),
            I::Fail => fun(vec![atom(TEXT_TYPE)], Y::Never),
            I::Push => fun(vec![list(element.clone()), element], atom("Unit")),
            I::PopLast => fun(vec![list(element.clone())], element),
            I::Remove => {
                self.require(s, Check::Key, vec![element.clone()]);
                let value = self.fresh();
                fun(
                    vec![app("OrderedMap", vec![element.clone(), value]), element],
                    atom("Bool"),
                )
            }
        };
        Ok(signature)
    }
    // A record field takes precedence over every call shape of an extension.
    fn member(
        &mut self,
        receiver: &Expr,
        name: &str,
        args: Option<&[Arg]>,
        expanded_types: Option<&[Y]>,
        span: Range,
    ) -> Result<(Y, Option<Parameters>)> {
        let recv = self.expr(receiver)?;
        let result = self.fresh();
        // A preceding field or subscript can determine this receiver's nominal type.
        if matches!(self.norm(&recv), Y::Var(_)) {
            self.solve()?;
        }
        let ty = self.norm(&recv);
        if let Y::Var(id) = ty {
            if self.rigid.get(&id).is_some_and(|rs| {
                rs.iter()
                    .any(|r| matches!(&r.kind, Check::Required(op) if op.name == name))
            }) {
                return self.required_member(receiver, id, name, args, expanded_types, span);
            }
        }
        let field = self.fields(&ty).is_some_and(|fs| fs.contains_key(name));
        let owned = match &ty {
            Y::Named(owner, _) if !field && self.decls.contains_key(owner) => {
                let key = crate::overloads::owned_name(name, owner);
                self.method(&key).map(|_| key)
            }
            _ => None,
        };
        let mut lookup = owned.as_deref().unwrap_or(name).to_owned();
        let mut method = self.method(&lookup).filter(|_| !field);
        if let (Some(arguments), Some(parameters)) =
            (args, method.as_ref().and_then(|b| b.params.as_deref()))
        {
            let selector = match expanded_types {
                None => crate::overloads::reduced_selector(
                    &lookup,
                    parameters.iter().map(|p| p.label.as_deref()),
                    arguments.iter().map(|(kind, _)| kind.label()),
                ),
                Some(types) => self.spread_selector(&lookup, parameters, arguments, types),
            };
            if let Some(selector) = selector {
                if let Some(variant) = self.method(&selector) {
                    lookup = selector;
                    method = Some(variant);
                }
            }
        }
        if matches!(&ty, Y::Var(id) if self.rigid.contains_key(id)) {
            let binding = method.ok_or_else(|| {
                self.error(span, "type", format!("the concept does not promise {name}"))
            })?;
            if binding.mutator {
                return Err(self.error(
                    span,
                    "type",
                    "a writable method needs a concrete receiver",
                ));
            }
            self.ready(binding.effect)?;
            let binding = self.method(&lookup).unwrap();
            let Y::Fn(mut inputs, result, contract) = self.instance(&binding, span) else {
                unreachable!()
            };
            self.unify(span, &ty, &inputs.remove(0))?;
            // A library algorithm used through its declared bounds has lexical
            // identity even when a concrete receiver has a field of this name.
            let slot = self.extension(binding.method_target.as_ref().unwrap());
            self.bind_method_effect(
                receiver,
                &ty,
                &format!("@derived/{lookup}"),
                MethodSite::Derived(slot),
                binding.effect,
                inputs.len(),
                span,
            )?;
            return Ok((Y::Fn(inputs, result, contract.bound()), binding.params));
        }
        if let (Y::Var(_), Some(arguments)) = (&ty, args) {
            if arguments
                .iter()
                .any(|(kind, _)| matches!(kind, ArgumentKind::Unpack))
            {
                return Err(self.error(
                    span,
                    "type",
                    "argument unpacking requires a known method signature",
                ));
            }
            // Writable methods keep their place-aware dispatch. Value receivers
            // can infer a structural requirement directly from the call shape.
            if !method.as_ref().is_some_and(|b| b.mutator) {
                return self.inferred_method_call(
                    receiver,
                    ty,
                    name,
                    arguments,
                    method.as_ref(),
                    span,
                );
            }
        }
        if let Some(binding) = &method {
            self.ready(binding.effect)?;
            method = self.method(&lookup);
        }
        let constraint = if let Some(b) = &method {
            if let Y::Fn(inputs, _, _) = self.norm(&b.ty) {
                self.bind_method_effect(
                    receiver,
                    &recv,
                    owned.as_deref().unwrap_or(name),
                    if b.mutator {
                        MethodSite::Mutator(self.extension(b.method_target.as_ref().unwrap()))
                    } else {
                        MethodSite::Extension(self.extension(b.method_target.as_ref().unwrap()))
                    },
                    b.effect,
                    inputs.len() - 1,
                    span,
                )?;
            }
            Check::Member(name.to_owned(), Box::new(b.clone()))
        } else {
            if field && matches!(&ty,Y::Named(id,_) if id == crate::PATTERN_TYPE) {
                self.origins.insert((self.path.clone(), span), 0);
            } else {
                self.field_origin(receiver, name, span);
            }
            Check::Field(name.to_owned())
        };
        self.require(span, constraint, vec![recv, result.clone()]);
        Ok((result, method.and_then(|b| b.params)))
    }
    fn spread_selector(
        &self,
        name: &str,
        parameters: &[Parameter],
        args: &[Arg],
        types: &[Y],
    ) -> Option<String> {
        let mut shape = Vec::new();
        for ((kind, _), ty) in args.iter().zip(types) {
            match kind {
                ArgumentKind::Positional => shape.push(None),
                ArgumentKind::Named(label) => shape.push(Some(label.as_str())),
                ArgumentKind::Unpack => {
                    let ty = self.norm(ty);
                    if let Y::Tuple(items) = ty {
                        shape.resize(shape.len() + items.len(), None);
                    } else {
                        let fields = self.fields(&ty)?;
                        shape.extend(
                            parameters
                                .iter()
                                .filter_map(|p| p.label.as_deref())
                                .filter(|label| fields.contains_key(*label))
                                .map(Some),
                        );
                    }
                }
            }
        }
        crate::overloads::reduced_selector(
            name,
            parameters.iter().map(|p| p.label.as_deref()),
            shape.into_iter(),
        )
    }

    fn call(&mut self, callee: &Expr, args: &[Arg], s: Range) -> Result<Y> {
        if let E::Name(n) = &callee.kind {
            if let Some(binding) = self.find(n).filter(|b| b.intrinsic.is_some()).cloned() {
                if !crate::core_module(&self.path) {
                    return Err(self.error(
                        s,
                        "type",
                        "intrinsic bindings are private to std/core",
                    ));
                }
                let n = binding.intrinsic.unwrap();
                if args
                    .iter()
                    .any(|(kind, _)| !matches!(kind, ArgumentKind::Positional))
                {
                    return Err(self.error(s, "type", "intrinsic arguments are positional"));
                }
                let types = args
                    .iter()
                    .map(|(_, e)| self.expr(e))
                    .collect::<Result<Vec<_>>>()?;
                if matches!(n, I::Recognize | I::MatchStep | I::MatchRegion) {
                    if let Some((_, driver)) = args.get(1) {
                        self.readonly_driver(driver)?;
                    }
                }
                if matches!(n, I::Recognize | I::MatchStep) {
                    if let Some((_, wrap)) = args.get(if n == I::Recognize { 4 } else { 5 }) {
                        self.call_effect(self.origin(wrap), vec![None], s);
                    }
                }
                if n == I::PrintLine {
                    self.note_effect(None);
                }
                if n.writes_receiver() {
                    if let Some((_, target)) = args.first() {
                        self.write_target(target)?;
                    }
                }
                let signature = self.instance(&binding, s);
                return self.call_type(&signature, &types, s);
            }
        }
        let mut delayed = Vec::new();
        let spread_types = if matches!(&callee.kind, E::Field(..))
            && args
                .iter()
                .any(|(kind, _)| matches!(kind, ArgumentKind::Unpack))
        {
            let types = self.argument_types(args, &mut delayed)?;
            self.solve()?;
            Some(types)
        } else {
            None
        };
        let (ty, params) = match &callee.kind {
            E::Field(receiver, name) => self.member(
                receiver,
                name,
                Some(args),
                spread_types.as_deref(),
                callee.span,
            )?,
            E::Name(n) => (
                self.expr(callee)?,
                self.find(n).and_then(|b| b.params.clone()),
            ),
            _ => (self.expr(callee)?, None),
        };
        let mut actual = match spread_types {
            Some(types) => types,
            None => self.argument_types(args, &mut delayed)?,
        };
        let supplied = args.iter().map(|(kind, expr)| (kind, expr.span));
        let plan = self.bind_arguments(params.as_deref(), supplied, &actual, s)?;
        if !delayed.is_empty() {
            if matches!(self.norm(&ty), Y::Var(_)) {
                self.solve()?;
            }
            if let Y::Fn(inputs, _, _) = self.norm(&ty) {
                let ordered = plan
                    .as_ref()
                    .map_or(actual.as_slice(), |(_, slots)| slots.as_slice());
                // Infer shared parameter types from ordinary arguments first.
                // For example, piping a tuple supplies its shape to the stage.
                for (slot, input) in ordered.iter().zip(&inputs) {
                    if !matches!(self.norm(slot), Y::Var(_) | Y::Fn(..) | Y::Never) {
                        self.unify(s, slot, input)?;
                    }
                }
                for (slot, input) in ordered.iter().zip(&inputs) {
                    if let Y::Fn(params, result, _) = self.norm(input) {
                        if matches!(self.norm(slot), Y::Var(_)) {
                            let out = if self.optional_result(&result, s).is_some() {
                                *result
                            } else {
                                self.fresh()
                            };
                            self.unify(s, slot, &fun(params, out))?;
                        }
                    }
                }
            }
            for i in delayed {
                let hint = self.norm(&actual[i]);
                let expr = &args[i].1;
                let found = self.expr_hinted(expr, false, Some(&hint))?;
                self.unify(expr.span, &actual[i], &found)?;
            }
        }
        let callable = self.origin(callee);
        let passed = if let Some((plan, ordered)) = plan {
            actual = ordered;
            let passed = plan
                .iter()
                .map(|source| {
                    let (expr, field) = match source {
                        ArgumentSource::Default(slot) => {
                            return params.as_ref().unwrap()[*slot].default.unwrap()
                        }
                        ArgumentSource::Direct(i) => (&args[*i].1, None),
                        ArgumentSource::TupleItem(i, item) => match &args[*i].1.kind {
                            E::Tuple(items) => (&items[*item], None),
                            _ => return (args[*i].1.span, None),
                        },
                        ArgumentSource::RecordField(i, field) => match &args[*i].1.kind {
                            E::Record(_, fields) => {
                                (&fields.iter().find(|(n, _)| n == field).unwrap().1, None)
                            }
                            _ => (&args[*i].1, Some(field)),
                        },
                    };
                    (
                        expr.span,
                        field.map_or_else(
                            || self.origin(expr),
                            |f| self.known_field_origin(expr, f),
                        ),
                    )
                })
                .collect::<Vec<_>>();
            self.layout()
                .calls
                .entry(s[0])
                .or_default()
                .insert(s[1], plan);
            passed
        } else {
            args.iter().map(|(_, e)| (e.span, self.origin(e))).collect()
        };
        self.callback_obligations(callable, &passed)?;
        let passed = passed
            .into_iter()
            .map(|(_, origin)| origin)
            .collect::<Vec<_>>();
        self.factory_result(s, callable, &passed);
        self.typed_call_effect(callable, passed, s, Some(ty.clone()));
        self.call_type(&ty, &actual, s)
    }

    // Bind named/default/unpacked slots before checking inline callbacks. A
    // callback can then see the optional result type of its actual parameter.
    fn argument_types(&mut self, args: &[Arg], delayed: &mut Vec<usize>) -> Result<Vec<Y>> {
        fn callback(e: &Expr) -> bool {
            matches!(e.kind, E::Lambda(..) | E::Match(None, _))
        }
        args.iter()
            .enumerate()
            .map(|(i, (kind, e))| {
                let shape = match (&e.kind, kind) {
                    _ if callback(e) => self.fresh(),
                    (E::Tuple(xs), ArgumentKind::Unpack) if xs.iter().any(callback) => {
                        Y::Tuple(xs.iter().map(|_| self.fresh()).collect())
                    }
                    (E::Record(None, fs), ArgumentKind::Unpack)
                        if fs.iter().any(|(_, x)| callback(x)) =>
                    {
                        Y::Record(fs.iter().map(|(n, _)| (n.clone(), self.fresh())).collect())
                    }
                    _ => return self.expr(e),
                };
                delayed.push(i);
                Ok(shape)
            })
            .collect()
    }
    pub(super) fn bind_arguments<'a>(
        &mut self,
        params: Option<&[Parameter]>,
        args: impl ExactSizeIterator<Item = (&'a ArgumentKind, Range)> + Clone,
        actual: &[Y],
        site: Range,
    ) -> Result<Option<(Vec<ArgumentSource>, Vec<Y>)>> {
        if params.is_none_or(|ps| ps.iter().all(|p| p.default.is_none()))
            && args
                .clone()
                .all(|(kind, _)| matches!(kind, ArgumentKind::Positional))
        {
            return Ok(None);
        }
        if args
            .clone()
            .any(|(kind, _)| matches!(kind, ArgumentKind::Unpack))
        {
            self.solve()?;
        }
        let count = args.len();
        let mut slots = vec![None; params.map_or(0, <[Parameter]>::len)];
        let mut positional = 0;
        let mut named = false;
        for (index, ((kind, span), ty)) in args.zip(actual).enumerate() {
            let ty = self.norm(ty);
            let put_named = |slot: &mut Option<_>, label: &str, value| {
                if slot.replace(value).is_some() {
                    return Err(self.error(
                        span,
                        "type",
                        format!("parameter {label} is supplied more than once"),
                    ));
                }
                Ok(())
            };
            let mut add_positional = |source, ty| {
                if named {
                    return Err(self.error(
                        span,
                        "type",
                        "positional argument follows a named argument",
                    ));
                }
                if params.is_none() {
                    slots.push(Some((source, ty)));
                } else if let Some(slot) = slots.get_mut(positional) {
                    *slot = Some((source, ty));
                } else {
                    return Err(self.error(span, "type", "too many positional arguments"));
                }
                positional += 1;
                Ok(())
            };
            match kind {
                ArgumentKind::Positional => add_positional(ArgumentSource::Direct(index), ty)?,
                ArgumentKind::Named(label) => {
                    named = true;
                    let params = params.ok_or_else(|| {
                        self.error(span, "type", "function values take positional arguments")
                    })?;
                    let slot = params
                        .iter()
                        .position(|p| p.label.as_ref() == Some(label))
                        .ok_or_else(|| {
                            self.error(span, "type", format!("unknown argument label {label}:"))
                        })?;
                    put_named(&mut slots[slot], label, (ArgumentSource::Direct(index), ty))?;
                }
                ArgumentKind::Unpack => {
                    if let Y::Tuple(items) = ty {
                        for (item, ty) in items.into_iter().enumerate() {
                            add_positional(ArgumentSource::TupleItem(index, item), ty)?;
                        }
                    } else if let Some(fields) = self.fields(&ty) {
                        named = true;
                        let params = params.ok_or_else(|| {
                            self.error(
                                span,
                                "type",
                                "record unpacking requires a function declaration",
                            )
                        })?;
                        let mut extra = fields.len();
                        for (slot, parameter) in params.iter().enumerate() {
                            let Some(label) = &parameter.label else {
                                continue;
                            };
                            let Some(ty) = fields.get(label) else {
                                continue;
                            };
                            extra -= 1;
                            let field = ArgumentSource::RecordField(index, label.clone());
                            put_named(&mut slots[slot], label, (field, ty.clone()))?;
                        }
                        if extra != 0
                            && slots.iter().enumerate().any(|(slot, argument)| {
                                argument.is_none() && params[slot].default.is_none()
                            })
                        {
                            return Err(self.error(span, "type", "record with extra fields must supply every remaining required parameter"));
                        }
                    } else {
                        return Err(self.error(
                            span,
                            "type",
                            "unpacking requires a statically known tuple or record",
                        ));
                    }
                }
            }
        }
        let bound = slots
            .into_iter()
            .enumerate()
            .map(|(slot, source)| {
                if let Some(source) = source {
                    return Ok(source);
                }
                let param = &params.unwrap()[slot];
                if param.default.is_some() {
                    return Ok((ArgumentSource::Default(slot), self.fresh()));
                }
                let parameter = param
                    .label
                    .clone()
                    .unwrap_or_else(|| (slot + 1).to_string());
                Err(self.error(
                    site,
                    "type",
                    format!("missing argument for parameter {parameter}"),
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        // A trailing record may supply only extra fields. It still evaluates
        // once, but contributes no argument to the invocation.
        let identity = bound.len() == count
            && bound.iter().enumerate().all(
                |(index, (source, _))| matches!(source, ArgumentSource::Direct(arg) if *arg == index),
            );
        Ok((!identity).then(|| bound.into_iter().unzip()))
    }
    pub(super) fn index_type(
        &mut self,
        x: &Expr,
        k: &Expr,
        default: Option<&Expr>,
        span: Range,
        read: bool,
    ) -> Result<Y> {
        let recv = self.expr(x)?;
        let key = self.expr(k)?;
        let val = self.fresh();
        let types = vec![recv, key, val.clone()];
        self.index_types
            .insert((self.path.clone(), span), types.clone());
        if read || default.is_some() {
            let effect = self.operation_effect(vec![self.origin(x), self.origin(k)], span);
            let tuple_index = match &k.kind {
                E::Lit(Lit::Int(n)) => n.replace('_', "").parse().ok(),
                _ => None,
            };
            self.require(
                span,
                Check::Index(default.is_some(), effect, tuple_index),
                types,
            );
        }
        if let Some(expr) = default {
            let ty = self.expr(expr)?;
            self.unify(expr.span, &val, &ty)?;
        }
        Ok(val)
    }
    pub(super) fn expr(&mut self, e: &Expr) -> Result<Y> {
        self.expr_hinted(e, false, None)
    }
    pub(super) fn expr_hinted(&mut self, e: &Expr, returning: bool, hint: Option<&Y>) -> Result<Y> {
        let s = e.span;
        Ok(match &e.kind {
            E::Lit(l) => self.literal_type(l, s)?,
            E::Interpolate(parts, _) => {
                for (_, mode, expr) in parts {
                    let ty = self.expr(expr)?;
                    self.require(expr.span, Check::Output(*mode), vec![ty]);
                }
                self.text_type(s)?
            }
            E::Name(n) => self.read(n, s)?,
            E::Tuple(xs) => {
                let fields = match hint {
                    Some(Y::Tuple(xs)) => xs.as_slice(),
                    _ => &[],
                };
                Y::Tuple(
                    xs.iter()
                        .enumerate()
                        .map(|(i, x)| self.expr_hinted(x, false, fields.get(i)))
                        .collect::<Result<_>>()?,
                )
            }
            E::List(xs) => {
                let ty = self.fresh();
                for x in xs {
                    let a = self.expr(x)?;
                    self.unify(x.span, &ty, &a)?;
                }
                if xs.is_empty() && !e.generated {
                    self.empty.push((ty.clone(), self.path.clone(), s));
                }
                list(ty)
            }
            E::Record(None, fs) if fs.is_empty() => {
                let k = self.fresh();
                let v = self.fresh();
                let ty = app("OrderedMap", vec![k.clone(), v]);
                self.require(s, Check::Key, vec![k]);
                self.empty.push((ty.clone(), self.path.clone(), s));
                ty
            }
            E::Record(name, fs) => {
                let mut fields = Map::new();
                for (n, x) in fs {
                    self.record_fields.insert(n.clone());
                    let field_hint = match hint {
                        Some(Y::Record(fs)) => fs.get(n),
                        _ => None,
                    };
                    let t = self.expr_hinted(x, false, field_hint)?;
                    if fields.insert(n.clone(), t).is_some() {
                        return Err(self.error(x.span, "type", format!("duplicate field {n}")));
                    }
                }
                let origins = fs
                    .iter()
                    .filter_map(|(name, value)| Some((name.clone(), self.origin(value)?)))
                    .collect();
                self.record_origin(s, origins);
                let anon = Y::Record(fields);
                if let Some(n) = name {
                    let ty = self.named_fresh(n, s)?;
                    if matches!(&ty,Y::Named(id,_) if self.decls.get(id).and_then(|d|d.field_owner.as_ref()).is_some_and(|owner|owner!=&self.path))
                    {
                        return Err(self.error(
                            s,
                            "type",
                            format!(
                                "the record constructor for {n} is private to its defining module"
                            ),
                        ));
                    }
                    if matches!(&ty,Y::Named(id,_) if id == crate::PATTERN_TYPE) {
                        if let Some((_, driver)) = fs.first() {
                            self.readonly_driver(driver)?;
                        }
                    }
                    let fs = self
                        .fields(&ty)
                        .ok_or_else(|| self.error(s, "type", format!("{n} is not a record")))?;
                    self.unify(s, &Y::Record(fs), &anon)?;
                    let id = match &ty {
                        Y::Named(id, _) => Some(id.clone()),
                        _ => None,
                    };
                    self.layout().records.insert(n.clone(), id);
                    ty
                } else {
                    anon
                }
            }
            E::Resource(path) => {
                crate::resolve(&self.path, path).map_err(|m| self.error(s, "module", m))?;
                self.note_effect(None);
                self.text_type(s)?
            }
            E::Unary(op, x) => {
                let t = self.expr(x)?;
                let required = atom(if op == "not" { "Bool" } else { "Int" });
                self.unify(s, &required, &t)?;
                required
            }
            E::Binary(op, a, b) => {
                let left = self.expr(a)?;
                let right = self.expr(b)?;
                if op == "in" {
                    let effect = self.operation_effect(vec![self.origin(b), self.origin(a)], s);
                    self.require(s, Check::Contains(effect), vec![right, left]);
                    atom("Bool")
                } else {
                    self.unify(s, &left, &right)?;
                    match op.as_str() {
                        "==" | "!=" => {
                            self.require(s, Check::Eq, vec![left]);
                            atom("Bool")
                        }
                        "<" | "<=" | ">" | ">=" => {
                            let effect =
                                self.operation_effect(vec![self.origin(a), self.origin(b)], s);
                            self.require(s, Check::Ord(Some(effect)), vec![left]);
                            atom("Bool")
                        }
                        "??" => {
                            let effect = self.operation_effect(vec![self.origin(a)], s);
                            self.require(s, Check::Fallback(effect), vec![left.clone()]);
                            left
                        }
                        "+" => {
                            self.require(s, Check::Add, vec![left.clone()]);
                            left
                        }
                        _ => {
                            self.unify(s, &left, &atom("Int"))?;
                            atom("Int")
                        }
                    }
                }
            }
            E::Call(c, args) => self.call(c, args, s)?,
            E::Field(x, n) => self.member(x, n, None, None, s)?.0,
            E::Index(x, k, d) => self.index_type(x, k, d.as_deref(), s, true)?,
            E::Lambda(ps, body) => {
                let id = self.effect();
                self.origins.insert((self.path.clone(), s), id);
                let mut obligations = Vec::new();
                let args = ps
                    .iter()
                    .map(|p| match &p.annotation {
                        Some(t) => self.parameter_type(t, &mut obligations),
                        None => Ok(self.fresh()),
                    })
                    .collect::<Result<Vec<_>>>()?;
                let out = self.callback_result_hint(hint, &args, s)?;
                self.function(id, ps, body, &args, &out, &obligations)?;
                self.pending.extend(obligations);
                fun(args, out)
            }
            E::If(c, yes, no) => {
                let cond = self.expr(c)?;
                self.unify(c.span, &atom("Bool"), &cond)?;
                let a = self.block_mode(yes, returning && no.is_some())?;
                if let Some(no) = no {
                    let b = self.block_mode(no, returning)?;
                    if returning {
                        Y::Never
                    } else {
                        self.join_branches(s, &a, &b)?
                    }
                } else {
                    atom("Unit")
                }
            }
            E::Block(body) => self.block_mode(body, returning)?,
            E::Match(subject, arms) => {
                if let Some(x) = subject {
                    let t = self.expr(x)?;
                    let out = self.arms(arms, &t, returning)?;
                    self.check_match_coverage(arms, &t, s);
                    out
                } else {
                    let t = self.fresh();
                    let id = self.effect();
                    self.origins.insert((self.path.clone(), s), id);
                    let (cur, ret, lp) = (self.current.replace(id), self.ret.take(), self.loops);
                    self.loops = 0;
                    let out = self.callback_result_hint(hint, std::slice::from_ref(&t), s)?;
                    self.ret = Some(ReturnSites::new(out.clone()));
                    self.arms(arms, &t, true)?;
                    self.check_match_coverage(arms, &t, s);
                    self.finish_returns(s, &out)?;
                    self.current = cur;
                    self.ret = ret;
                    self.loops = lp;
                    fun(vec![t], out)
                }
            }
            E::Grammar(rules) => {
                self.require_pattern(s)?;
                let out = self.fresh();
                for (seq, proj) in rules {
                    self.scopes.push(Scope::default());
                    let (t, binds) = self.sequence(seq)?;
                    for (n, b) in binds {
                        self.define(&n, Binding::new(b), s)?;
                    }
                    let t = if let Some(x) = proj {
                        let id = self.effect();
                        let owner = self.current.replace(id);
                        let value = self.expr(x)?;
                        self.current = owner;
                        self.callsafe.push((id, self.path.clone(), x.span));
                        value
                    } else {
                        t.unwrap_or_else(|| atom("Unit"))
                    };
                    self.unify(s, &out, &t)?;
                    self.scopes.pop();
                }
                app(crate::PATTERN_TYPE, vec![out])
            }
        })
    }
}
