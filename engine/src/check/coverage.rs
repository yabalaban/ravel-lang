//! Check typed patterns after inference has resolved the subject types.
use super::*;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Constructor {
    Unit,
    Bool(bool),
    Tuple,
    Variant(String),
    Nil,
    Cons,
}

#[derive(Clone)]
enum Pattern {
    Any,
    Case(Constructor, Vec<Pattern>),
    Refutable,
}

impl From<&Pat> for Pattern {
    fn from(pattern: &Pat) -> Self {
        match &pattern.kind {
            P::Name(_) | P::Wildcard | P::Record(_) => Self::Any,
            P::Lit(Lit::Unit) => Self::Case(Constructor::Unit, vec![]),
            P::Lit(Lit::Bool(value)) => Self::Case(Constructor::Bool(*value), vec![]),
            P::Tuple(parts) => {
                Self::Case(Constructor::Tuple, parts.iter().map(Self::from).collect())
            }
            P::Apply(name, args) if name.as_bytes().first().is_some_and(u8::is_ascii_uppercase) => {
                Self::Case(
                    Constructor::Variant(name.clone()),
                    args.iter().map(Self::from).collect(),
                )
            }
            P::List(items, rest) => items.iter().rev().fold(
                rest.as_deref()
                    .map(Self::from)
                    .unwrap_or_else(|| Self::Case(Constructor::Nil, vec![])),
                |tail, head| Self::Case(Constructor::Cons, vec![Self::from(head), tail]),
            ),
            _ => Self::Refutable,
        }
    }
}

impl Constructor {
    fn format(&self, args: &[String]) -> String {
        match self {
            Self::Unit => "()".into(),
            Self::Bool(value) => value.to_string(),
            Self::Tuple => format!("({})", args.join(", ")),
            Self::Variant(name) if args.is_empty() => name.clone(),
            Self::Variant(name) => format!("{name}({})", args.join(", ")),
            Self::Nil => "[]".into(),
            Self::Cons if args[1] == "[]" => format!("[{}]", args[0]),
            Self::Cons if args[1] == "_" => format!("[{}, .._]", args[0]),
            Self::Cons => format!("[{}, {}]", args[0], &args[1][1..args[1].len() - 1]),
        }
    }
}

pub(super) struct Coverage {
    subject: Y,
    rows: Vec<Vec<Pattern>>,
    path: String,
    span: Range,
    binding: bool,
}

impl Cx<'_> {
    pub(super) fn check_match_coverage(&mut self, arms: &[Arm], subject: &Y, span: Range) {
        let rows = arms
            .iter()
            .filter_map(|Arm(pattern, _, guard)| {
                (guard.is_none()
                    || guard
                        .as_ref()
                        .is_some_and(|g| matches!(g.kind, E::Lit(Lit::Bool(true)))))
                .then(|| vec![Pattern::from(pattern)])
            })
            .collect();
        self.coverage.push(Coverage {
            subject: subject.clone(),
            rows,
            path: self.path.clone(),
            span,
            binding: false,
        });
    }

    pub(super) fn check_binding_coverage(&mut self, pattern: &Pat, subject: &Y) {
        let pattern_shape = Pattern::from(pattern);
        if matches!(pattern_shape, Pattern::Any) {
            return;
        }
        self.coverage.push(Coverage {
            subject: subject.clone(),
            rows: vec![vec![pattern_shape]],
            path: self.path.clone(),
            span: pattern.span,
            binding: true,
        });
    }

    pub(super) fn verify_coverage(&self) -> Result<()> {
        for check in &self.coverage {
            if let Some(missing) = self.uncovered(&check.rows, &[self.norm(&check.subject)]) {
                let message = if check.binding {
                    format!(
                        "refutable binding pattern does not cover {}; use a case or expect",
                        missing[0]
                    )
                } else {
                    format!("non-exhaustive match; missing case {}", missing[0])
                };
                return Err(self
                    .p
                    .error(&check.path, check.span, "compile", "type", message));
            }
        }
        Ok(())
    }

    fn constructors(&self, ty: &Y) -> Vec<(Constructor, Vec<Y>)> {
        match ty {
            Y::Tuple(args) => vec![(Constructor::Tuple, args.clone())],
            Y::Named(name, args) if name == "Array" => vec![
                (Constructor::Nil, vec![]),
                (Constructor::Cons, vec![args[0].clone(), ty.clone()]),
            ],
            Y::Named(name, _) if name == "Unit" => vec![(Constructor::Unit, vec![])],
            Y::Named(name, _) if name == "Bool" => vec![
                (Constructor::Bool(false), vec![]),
                (Constructor::Bool(true), vec![]),
            ],
            Y::Named(name, args) => self.decls.get(name).map_or_else(Vec::new, |decl| {
                let sub = decl
                    .vars
                    .iter()
                    .copied()
                    .zip(args.iter().cloned())
                    .collect();
                decl.variants
                    .iter()
                    .map(|(tag, args)| {
                        (
                            Constructor::Variant(tag.clone()),
                            args.iter()
                                .map(|arg| self.norm(&arg.replace(&sub)))
                                .collect(),
                        )
                    })
                    .collect()
            }),
            _ => vec![],
        }
    }

    fn uncovered(&self, rows: &[Vec<Pattern>], types: &[Y]) -> Option<Vec<String>> {
        let Some((first, rest)) = types.split_first() else {
            return rows.is_empty().then(Vec::new);
        };
        if first == &Y::Never {
            return None;
        }
        // A wildcard row already covers this entire product.
        if rows
            .iter()
            .any(|row| row.iter().all(|p| matches!(p, Pattern::Any)))
        {
            return None;
        }
        let constructors = self.constructors(first);
        let present = rows
            .iter()
            .filter_map(|row| match &row[0] {
                Pattern::Case(tag, _) => Some(tag.clone()),
                _ => None,
            })
            .collect::<Set<_>>();
        if constructors.is_empty() || constructors.iter().any(|(tag, _)| !present.contains(tag)) {
            let defaults = rows
                .iter()
                .filter_map(|row| matches!(row[0], Pattern::Any).then(|| row[1..].to_vec()))
                .collect::<Vec<_>>();
            let mut tail = self.uncovered(&defaults, rest)?;
            let head = constructors
                .iter()
                .find(|(tag, _)| !present.contains(tag))
                .map_or_else(
                    || "_".into(),
                    |(tag, args)| tag.format(&vec!["_".to_owned(); args.len()]),
                );
            tail.insert(0, head);
            return Some(tail);
        }
        for (constructor, args) in constructors {
            let specialized = rows
                .iter()
                .filter_map(|row| {
                    let mut head = match &row[0] {
                        Pattern::Any => vec![Pattern::Any; args.len()],
                        Pattern::Case(tag, fields) if tag == &constructor => fields.clone(),
                        _ => return None,
                    };
                    head.extend_from_slice(&row[1..]);
                    Some(head)
                })
                .collect::<Vec<_>>();
            let arity = args.len();
            let columns = args
                .into_iter()
                .chain(rest.iter().cloned())
                .collect::<Vec<_>>();
            if let Some(mut witness) = self.uncovered(&specialized, &columns) {
                let head = constructor.format(&witness[..arity]);
                witness.splice(..arity, [head]);
                return Some(witness);
            }
        }
        None
    }
}
