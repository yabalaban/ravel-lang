use super::*;
use crate::ArgumentSource;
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
                "an intrinsic requires a direct standard-library call",
            ));
        }
        self.ready(b.effect)?;
        let b = self.find(n).unwrap();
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
    pub(super) fn write(&mut self, e: &Expr) -> Result<()> {
        self.write_target(e)
    }
    pub(super) fn intrinsic_signature(&mut self, n: &str, s: Range) -> Result<Y> {
        if matches!(
            n,
            "__slice_text" | "__after_literal" | "__reject_region" | "__recognize" | "__fail"
        ) {
            self.text_type(s)?;
        }
        let element = self.fresh();
        let pos = pair(atom("Int"), atom("Int"));
        let signature = match n {
            "__len" => {
                self.require(s, Check::Size, vec![element.clone()]);
                fun(vec![element], atom("Int"))
            }
            "__dense_len" => {
                self.require(s, Check::Indices, vec![element.clone()]);
                fun(vec![element], atom("Int"))
            }

            "__slice_text" => fun(
                vec![atom(TEXT_TYPE), atom("Int"), atom("Int")],
                atom(TEXT_TYPE),
            ),
            "__match_region" => fun(
                vec![
                    atom(crate::PATTERN_INPUT),
                    pattern_driver(element.clone()),
                    atom("Int"),
                    atom("Int"),
                ],
                element,
            ),
            "__match_step" => {
                let wrapped = self.fresh();
                fun(
                    vec![
                        atom(crate::PATTERN_INPUT),
                        pattern_driver(element.clone()),
                        atom("Int"),
                        atom("Int"),
                        atom("Bool"),
                        fun(vec![element], wrapped.clone()),
                        wrapped.clone(),
                    ],
                    pair(atom("Int"), wrapped),
                )
            }
            "__line_bounds" | "__word_bounds" => fun(
                vec![atom(crate::PATTERN_INPUT), atom("Int"), atom("Int")],
                pos,
            ),
            "__after_literal" => fun(
                vec![
                    atom(crate::PATTERN_INPUT),
                    atom("Int"),
                    atom("Int"),
                    atom(TEXT_TYPE),
                ],
                atom("Int"),
            ),
            "__reject_region" => fun(
                vec![atom(crate::PATTERN_INPUT), atom("Int"), atom(TEXT_TYPE)],
                Y::Never,
            ),
            "__recognize" => {
                let wrapped = self.fresh();
                fun(
                    vec![
                        atom(TEXT_TYPE),
                        pattern_driver(element.clone()),
                        atom("Int"),
                        atom("Bool"),
                        fun(vec![element], wrapped.clone()),
                        wrapped.clone(),
                    ],
                    pair(atom("Int"), wrapped),
                )
            }
            "__cursor" => {
                let source = self.fresh();
                let result = self.fresh();
                self.require(s, Check::StorageIter, vec![source.clone(), element.clone()]);
                fun(
                    vec![source, fun(vec![element], result.clone()), result.clone()],
                    fun(vec![], result),
                )
            }
            "__fail" => fun(vec![atom(TEXT_TYPE)], Y::Never),
            "__push" => fun(vec![list(element.clone()), element], atom("Unit")),
            "__pop_last" => fun(vec![list(element.clone())], element),
            "__remove" => {
                let storage = self.fresh();
                self.require(
                    s,
                    Check::KeyedStorage,
                    vec![storage.clone(), element.clone()],
                );
                fun(vec![storage, element], atom("Bool"))
            }
            "__add" => {
                self.require(s, Check::Key, vec![element.clone()]);
                fun(
                    vec![app(crate::SET_TYPE, vec![element.clone()]), element],
                    atom("Unit"),
                )
            }
            _ => return Err(self.error(s, "type", format!("unknown primitive {n}"))),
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
    ) -> Result<(Y, Option<Binding>)> {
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
        if let (Some(arguments), Some(labels)) =
            (args, method.as_ref().and_then(|b| b.labels.as_ref()))
        {
            let parameters = &labels[1..];
            let selector = match expanded_types {
                None => crate::overloads::call_selector(&lookup, parameters.len(), arguments),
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
                self.error(
                    span,
                    "type",
                    format!("the concept does not promise {name}"),
                )
            })?;
            self.ready(binding.effect)?;
            let mut binding = self.method(&lookup).unwrap();
            let Y::Fn(mut inputs, result, contract) = self.instance(&binding, span) else {
                unreachable!()
            };
            self.unify(span, &ty, &inputs.remove(0))?;
            // A library algorithm used through its declared bounds has lexical
            // identity even when a concrete receiver has a field of this name.
            let selected = format!("@derived/{lookup}");
            self.bind_method_effect(receiver, &ty, &selected, binding.effect, inputs.len(), span)?;
            self.method_sites
                .entry(self.path.clone())
                .or_default()
                .insert(span[1], selected);
            binding.bind_receiver();
            return Ok((Y::Fn(inputs, result, contract.bound()), Some(binding)));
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
            if !method
                .as_ref()
                .and_then(|b| b.method_target.as_ref())
                .is_some_and(|(path, name)| {
                    path.starts_with("std/") && crate::builtins::writable_method(name)
                })
            {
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
            if lookup != name {
                self.method_sites
                    .entry(self.path.clone())
                    .or_default()
                    .insert(span[1], lookup.clone());
            }
            self.ready(binding.effect)?;
            method = self.method(&lookup);
        }
        let constraint = if let Some(b) = &method {
            if let Y::Fn(inputs, _, _) = self.norm(&b.ty) {
                self.bind_method_effect(
                    receiver,
                    &recv,
                    owned.as_deref().unwrap_or(name),
                    b.effect,
                    inputs.len() - 1,
                    span,
                )?;
            }
            Check::Member(name.to_owned(), Box::new(b.clone()))
        } else {
            if field && name == "run" && matches!(&ty,Y::Named(id,_) if id == crate::PATTERN_TYPE) {
                self.origins.insert((self.path.clone(), span), 0);
            } else {
                self.field_origin(receiver, name, span);
            }
            Check::Field(name.to_owned())
        };
        self.require(span, constraint, vec![recv, result.clone()]);
        if let Some(binding) = method.as_mut() {
            binding.bind_receiver();
        }
        Ok((result, method))
    }
    fn spread_selector(
        &self,
        name: &str,
        parameters: &[Option<String>],
        args: &[Arg],
        types: &[Y],
    ) -> Option<String> {
        let mut positional = 0;
        let mut named = Set::new();
        for ((kind, _), ty) in args.iter().zip(types) {
            match kind {
                ArgumentKind::Positional => positional += 1,
                ArgumentKind::Named(label) => {
                    if !parameters.contains(&Some(label.clone())) {
                        return None;
                    }
                    named.insert(label.clone());
                }
                ArgumentKind::Unpack => {
                    let ty = self.norm(ty);
                    if let Y::Tuple(items) = ty {
                        positional += items.len();
                    } else {
                        let fields = self.fields(&ty)?;
                        named.extend(
                            fields
                                .into_keys()
                                .filter(|key| parameters.contains(&Some(key.clone()))),
                        );
                    }
                }
            }
        }
        let mut shape = vec![None; positional];
        shape.extend(
            parameters
                .iter()
                .filter_map(Option::as_deref)
                .filter(|label| named.contains(*label))
                .map(Some),
        );
        crate::overloads::reduced_selector(name, parameters.len(), shape.into_iter())
    }

    fn call(&mut self, callee: &Expr, args: &[Arg], s: Range) -> Result<Y> {
        if let E::Name(n) = &callee.kind {
            if let Some(binding) = self.find(n).filter(|b| b.intrinsic.is_some()) {
                if !self.path.starts_with("std/") {
                    return Err(self.error(
                        s,
                        "type",
                        "intrinsic bindings are private to the standard library",
                    ));
                }
                let n = binding.intrinsic.as_ref().unwrap();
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
                if matches!(
                    n.as_str(),
                    "__recognize" | "__match_step" | "__match_region"
                ) {
                    if let Some((_, driver)) = args.get(1) {
                        self.readonly_driver(driver)?;
                    }
                }
                if matches!(n.as_str(), "__recognize" | "__match_step") {
                    if let Some((_, wrap)) = args.get(if n == "__recognize" { 4 } else { 5 }) {
                        self.call_effect(self.origin(wrap), vec![None], s);
                    }
                }
                let signature = self.instance(&binding, s);
                return self.call_type(&signature, &types, s);
            }
        }
        let spread_types = if matches!(&callee.kind, E::Field(..))
            && args
                .iter()
                .any(|(kind, _)| matches!(kind, ArgumentKind::Unpack))
        {
            let types = args
                .iter()
                .map(|(_, expr)| self.expr(expr))
                .collect::<Result<Vec<_>>>()?;
            self.solve()?;
            Some(types)
        } else {
            None
        };
        let (ty, binding) = match &callee.kind {
            E::Field(receiver, name) => self.member(
                receiver,
                name,
                Some(args),
                spread_types.as_deref(),
                callee.span,
            )?,
            E::Name(n) => (self.expr(callee)?, self.find(n)),
            _ => (self.expr(callee)?, None),
        };
        let mut actual = match spread_types {
            Some(types) => types,
            None => args
                .iter()
                .map(|(_, expr)| self.expr(expr))
                .collect::<Result<Vec<_>>>()?,
        };
        let supplied = args
            .iter()
            .map(|(kind, expr)| (kind.clone(), expr.span))
            .collect::<Vec<_>>();
        let bound = self.bind_arguments(binding.as_ref(), &supplied, &actual, s)?;
        if let Some(bound) = &bound {
            actual = bound.iter().map(|(_, ty)| ty.clone()).collect();
        }
        let callable = self.origin(callee);
        let passed = match &bound {
            Some(bound) => bound
                .iter()
                .map(|(source, _)| {
                    let Some(index) = source.argument() else {
                        let ArgumentSource::Default(slot) = source else {
                            unreachable!()
                        };
                        return binding.as_ref().unwrap().defaults[*slot].unwrap();
                    };
                    let expr = &args[index].1;
                    let (span, origin) = match source {
                        ArgumentSource::Direct(_) => (expr.span, self.origin(expr)),
                        ArgumentSource::TupleItem(_, index) => match &expr.kind {
                            E::Tuple(items) => (items[*index].span, self.origin(&items[*index])),
                            _ => (expr.span, None),
                        },
                        ArgumentSource::RecordField(_, field) => match &expr.kind {
                            E::Record(_, fields) => {
                                let value =
                                    &fields.iter().find(|(name, _)| name == field).unwrap().1;
                                (value.span, self.origin(value))
                            }
                            _ => (expr.span, self.known_field_origin(expr, field)),
                        },
                        ArgumentSource::Default(_) => unreachable!(),
                    };
                    (span, origin)
                })
                .collect::<Vec<_>>(),
            None => args.iter().map(|(_, e)| (e.span, self.origin(e))).collect(),
        };
        self.callback_obligations(callable, &passed)?;
        let passed = passed
            .into_iter()
            .map(|(_, origin)| origin)
            .collect::<Vec<_>>();
        self.factory_result(s, callable, &passed);
        self.typed_call_effect(callable, passed, s, Some(ty.clone()));
        if let Some(bound) = bound {
            self.argument_orders
                .entry(self.path.clone())
                .or_default()
                .entry(s[0])
                .or_default()
                .insert(s[1], bound.into_iter().map(|(source, _)| source).collect());
        }
        self.call_type(&ty, &actual, s)
    }

    pub(super) fn bind_arguments(
        &mut self,
        binding: Option<&Binding>,
        args: &[(ArgumentKind, Range)],
        actual: &[Y],
        site: Range,
    ) -> Result<Option<Vec<(ArgumentSource, Y)>>> {
        let labels = binding.and_then(|b| b.labels.as_deref());
        let keyword_only = binding.map_or(&[][..], |b| b.keyword_only.as_slice());
        let defaults = binding.map_or(&[][..], |b| b.defaults.as_slice());
        if !keyword_only.iter().any(|&keyword| keyword)
            && defaults.iter().all(Option::is_none)
            && args
                .iter()
                .all(|(kind, _)| matches!(kind, ArgumentKind::Positional))
        {
            return Ok(None);
        }
        if args
            .iter()
            .any(|(kind, _)| matches!(kind, ArgumentKind::Unpack))
        {
            self.solve()?;
        }
        let mut slots = vec![None; labels.map_or(0, |labels| labels.len())];
        let mut positional = 0;
        let mut named = false;
        for (index, ((kind, span), ty)) in args.iter().zip(actual).enumerate() {
            let ty = self.norm(ty);
            let mut add_positional = |source, ty| {
                if named {
                    return Err(self.error(
                        *span,
                        "type",
                        "positional argument follows a named argument",
                    ));
                }
                if keyword_only.get(positional) == Some(&true) {
                    let label = labels.unwrap()[positional].as_ref().unwrap();
                    return Err(self.error(
                        *span,
                        "type",
                        format!("argument {} requires label {label}:", positional + 1),
                    ));
                }
                if labels.is_none() {
                    slots.push(Some((source, ty)));
                } else if let Some(slot) = slots.get_mut(positional) {
                    *slot = Some((source, ty));
                } else {
                    return Err(self.error(*span, "type", "too many positional arguments"));
                }
                positional += 1;
                Ok(())
            };
            match kind {
                ArgumentKind::Positional => add_positional(ArgumentSource::Direct(index), ty)?,
                ArgumentKind::Named(label) => {
                    named = true;
                    let labels = labels.ok_or_else(|| {
                        self.error(*span, "type", "function values take positional arguments")
                    })?;
                    let slot = labels
                        .iter()
                        .position(|name| name.as_ref() == Some(label))
                        .ok_or_else(|| {
                            self.error(*span, "type", format!("unknown argument label {label}:"))
                        })?;
                    if slots[slot]
                        .replace((ArgumentSource::Direct(index), ty))
                        .is_some()
                    {
                        return Err(self.error(
                            *span,
                            "type",
                            format!("parameter {label} is supplied more than once"),
                        ));
                    }
                }
                ArgumentKind::Unpack => {
                    if let Y::Tuple(items) = ty {
                        for (item, ty) in items.into_iter().enumerate() {
                            add_positional(ArgumentSource::TupleItem(index, item), ty)?;
                        }
                    } else if let Some(fields) = self.fields(&self.norm(&ty)) {
                        named = true;
                        let labels = labels.ok_or_else(|| {
                            self.error(
                                *span,
                                "type",
                                "record unpacking requires a function declaration",
                            )
                        })?;
                        let mut extra = fields.len();
                        for (slot, label) in labels.iter().enumerate() {
                            let Some(label) = label else { continue };
                            let Some(ty) = fields.get(label) else {
                                continue;
                            };
                            extra -= 1;
                            if slots[slot]
                                .replace((
                                    ArgumentSource::RecordField(index, label.clone()),
                                    ty.clone(),
                                ))
                                .is_some()
                            {
                                return Err(self.error(
                                    *span,
                                    "type",
                                    format!("parameter {label} is supplied more than once"),
                                ));
                            }
                        }
                        if extra != 0
                            && slots.iter().enumerate().any(|(slot, argument)| {
                                argument.is_none()
                                    && !defaults.get(slot).is_some_and(Option::is_some)
                            })
                        {
                            return Err(self.error(*span, "type", "record with extra fields must supply every remaining required parameter"));
                        }
                    } else {
                        return Err(self.error(
                            *span,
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
                if defaults.get(slot).is_some_and(Option::is_some) {
                    return Ok((ArgumentSource::Default(slot), self.fresh()));
                }
                let parameter = labels
                    .and_then(|labels| labels[slot].clone())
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
        let identity = bound.len() == args.len()
            && bound.iter().enumerate().all(
                |(index, (source, _))| matches!(source, ArgumentSource::Direct(arg) if *arg == index),
            );
        Ok((!identity).then_some(bound))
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
        let s = e.span;
        Ok(match &e.kind {
            E::Lit(l) => self.literal_type(l, s)?,
            E::Name(n) => self.read(n, s)?,
            E::Tuple(xs) => Y::Tuple(xs.iter().map(|x| self.expr(x)).collect::<Result<_>>()?),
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
                    let t = self.expr(x)?;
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
                        if let Some((_, driver)) = fs.iter().find(|(name, _)| name == "run") {
                            self.readonly_driver(driver)?;
                        }
                    }
                    let fs = self
                        .fields(&ty)
                        .ok_or_else(|| self.error(s, "type", format!("{n} is not a record")))?;
                    self.unify(s, &Y::Record(fs), &anon)?;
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
                let out = self.fresh();
                self.function(id, ps, body, &args, &out, &obligations)?;
                self.pending.extend(obligations);
                fun(args, out)
            }
            E::If(c, yes, no) => {
                let cond = self.expr(c)?;
                self.unify(c.span, &atom("Bool"), &cond)?;
                let a = self.block(yes)?;
                if let Some(no) = no {
                    let b = self.block(no)?;
                    self.join_branches(s, &a, &b)?
                } else {
                    atom("Unit")
                }
            }
            E::Block(body) => self.block(body)?,
            E::Match(subject, arms) => {
                if let Some(x) = subject {
                    let t = self.expr(x)?;
                    let out = self.arms(arms, &t)?;
                    self.check_match_coverage(arms, &t, s);
                    out
                } else {
                    let t = self.fresh();
                    let id = self.effect();
                    self.origins.insert((self.path.clone(), s), id);
                    let (cur, ret, lp) = (self.current.replace(id), self.ret.take(), self.loops);
                    self.loops = 0;
                    let out = self.fresh();
                    self.ret = Some(out.clone());
                    let a = self.arms(arms, &t)?;
                    self.check_match_coverage(arms, &t, s);
                    self.unify(s, &out, &a)?;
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
