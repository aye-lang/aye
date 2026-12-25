use crate::codes::E0131;
use crate::diag::{Error, Span};
use crate::sema::{FnDef, TArmBody, TExpr, TExprKind as E, TStmt, TStmtKind as S, Type, VarId};
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, Hash)]
struct Owner {
    root: VarId,
    fields: Vec<usize>,
}

fn owner(expr: &TExpr) -> Option<Owner> {
    match &expr.kind {
        E::Var(root) => Some(Owner {
            root: *root,
            fields: Vec::new(),
        }),
        E::AddrOf(x) | E::Deref(x) => owner(x),
        E::Field { base, index } => {
            let mut path = owner(base)?;
            path.fields.push(*index);
            Some(path)
        }
        _ => None,
    }
}

fn list_method(name: &str) -> Option<&str> {
    let (receiver, method) = name.rsplit_once('.')?;
    receiver.starts_with("std::list::List(").then_some(method)
}

#[derive(Clone)]
enum Source {
    Items(Owner),
    Copy(VarId),
}

fn indexed_source(expr: &TExpr) -> Option<Source> {
    match &expr.kind {
        E::Index { base, .. } => source(base),
        E::Field { base, .. } => indexed_source(base),
        E::Deref(ptr) => source(ptr),
        _ => None,
    }
}

fn source(expr: &TExpr) -> Option<Source> {
    match &expr.kind {
        E::Call { name, args, .. } if list_method(name) == Some("items") => {
            Some(Source::Items(owner(args.first()?)?))
        }
        E::Var(id) => Some(Source::Copy(*id)),
        E::Slice { base, .. } | E::SlicePtr(base) | E::PtrCast(base) => source(base),
        E::AddrOf(x) => indexed_source(x),
        _ => None,
    }
}

fn simple_arg(x: &TExpr) -> bool {
    match &x.kind {
        E::Var(_) | E::Int(_) | E::Float(_) | E::Bool(_) | E::Str(_) | E::Null | E::Global(_) => {
            true
        }
        E::AddrOf(x) | E::Deref(x) | E::Field { base: x, .. } | E::Cast(x) => simple_arg(x),
        _ => false,
    }
}

fn forwarded_call(f: &FnDef) -> Option<&str> {
    let (last, setup) = f.body.split_last()?;
    if !setup
        .iter()
        .all(|s| matches!(&s.kind, S::Let(_, x) if simple_arg(x)))
    {
        return None;
    }
    let mut x = match &last.kind {
        S::Expr(value) | S::Return(Some(value)) => value,
        _ => return None,
    };
    while let E::Try(inner) | E::OkWrap(inner) = &x.kind {
        x = inner;
    }
    if let E::Call { name, args, .. } = &x.kind
        && args.iter().all(simple_arg)
    {
        Some(name)
    } else {
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Slot {
    Local(VarId),
    Iteration(VarId),
}

enum Event<'a> {
    Read(Slot, Span),
    Bind(Slot, Option<Source>),
    Call(&'a str, Vec<Option<Owner>>, Span),
    FailedCall(&'a str, Vec<Option<Owner>>, Span),
    Overwrite(Owner),
    Branch(Vec<Vec<Event<'a>>>),
    Loop { body: Vec<Event<'a>>, repeats: bool },
    Break,
    Continue,
    Return,
}

fn error_paths<'a>(
    result: &'a TExpr,
    mut success: Vec<Event<'a>>,
    mut failure: Vec<Event<'a>>,
    out: &mut Vec<Event<'a>>,
) {
    expr(result, out);
    if matches!(result.kind, E::Call { .. })
        && let Some(Event::Call(name, args, at)) = out.pop()
    {
        failure.insert(0, Event::FailedCall(name, args.clone(), at));
        success.insert(0, Event::Call(name, args, at));
    }
    out.push(Event::Branch(vec![success, failure]));
}

fn expr<'a>(x: &'a TExpr, out: &mut Vec<Event<'a>>) {
    match &x.kind {
        E::Var(id) => out.push(Event::Read(Slot::Local(*id), x.span)),
        E::Call { name, args, .. } => {
            for arg in args {
                expr(arg, out);
            }
            out.push(Event::Call(
                name,
                args.iter()
                    .map(|a| {
                        matches!(a.ty, Type::Ptr(_, true))
                            .then(|| owner(a))
                            .flatten()
                    })
                    .collect(),
                x.span,
            ));
        }
        E::Binary {
            op: crate::ast::BinOp::And | crate::ast::BinOp::Or,
            lhs,
            rhs,
        } => {
            expr(lhs, out);
            let mut right = Vec::new();
            expr(rhs, &mut right);
            out.push(Event::Branch(vec![Vec::new(), right]));
        }
        E::Binary { lhs, rhs, .. }
        | E::Index {
            base: lhs,
            index: rhs,
        }
        | E::Create {
            alloc: lhs,
            value: rhs,
        } => {
            expr(lhs, out);
            expr(rhs, out);
        }
        E::Slice { base, lo, hi } => {
            expr(base, out);
            for bound in [lo, hi].into_iter().flatten() {
                expr(bound, out);
            }
        }
        E::Log { args, .. } | E::Intrinsic { args, .. } | E::ArrayLit(args) => {
            for arg in args {
                expr(arg, out);
            }
        }
        E::CallValue { callee: recv, args } | E::DynCall { recv, args, .. } => {
            expr(recv, out);
            for arg in args {
                expr(arg, out);
            }
        }
        E::StructLit(fields) | E::Variant { fields, .. } => {
            for (_, field) in fields {
                expr(field, out);
            }
        }
        E::Match { scrutinee, arms } => {
            expr(scrutinee, out);
            out.push(Event::Branch(arms.iter().map(|a| arm(&a.body)).collect()));
        }
        E::If { branches, els } => {
            let mut alternate = arm(els);
            for (cond, body) in branches.iter().rev() {
                let mut next = Vec::new();
                expr(cond, &mut next);
                next.push(Event::Branch(vec![arm(body), alternate]));
                alternate = next;
            }
            out.extend(alternate);
        }
        E::Catch {
            expr: first, body, ..
        } => error_paths(first, Vec::new(), arm(body), out),
        E::OrElse { expr: first, body } => {
            expr(first, out);
            out.push(Event::Branch(vec![Vec::new(), arm(body)]));
        }
        E::AllocSlice {
            alloc,
            value,
            len,
            old,
        } => {
            expr(alloc, out);
            if let Some(old) = old {
                expr(old, out);
            }
            expr(value, out);
            expr(len, out);
        }
        E::Print { arg, .. } => {
            if let Some(arg) = arg {
                expr(arg, out);
            }
        }
        E::Unwrap(x)
        | E::Some(x)
        | E::IsSome(x)
        | E::AddrOf(x)
        | E::Deref(x)
        | E::PtrCast(x)
        | E::Unary { expr: x, .. }
        | E::Cast(x)
        | E::Field { base: x, .. }
        | E::SlicePtr(x)
        | E::ArrayLen(x)
        | E::ArrayRepeat(x)
        | E::Try(x)
        | E::IsVariant { expr: x, .. }
        | E::ToDyn { ptr: x, .. }
        | E::Downcast { value: x, .. }
        | E::ToAllocator { ptr: x, .. }
        | E::OkWrap(x)
        | E::ErrWrap(x) => expr(x, out),
        E::SliceLen(x) => {
            if !matches!(x.kind, E::Var(_)) {
                expr(x, out);
            }
        }
        E::Int(_)
        | E::Float(_)
        | E::Bool(_)
        | E::Str(_)
        | E::Null
        | E::Global(_)
        | E::FnRef { .. }
        | E::HasLink(_)
        | E::TargetOs
        | E::SizeOf(_)
        | E::Zeroed
        | E::EmptySlice
        | E::ErrorValue(_)
        | E::Unreachable => {}
    }
}

fn arm(body: &TArmBody) -> Vec<Event<'_>> {
    match body {
        TArmBody::Block(stmts) => block(stmts),
        TArmBody::Expr(x) => {
            let mut out = Vec::new();
            expr(x, &mut out);
            out
        }
    }
}

fn block(stmts: &[TStmt]) -> Vec<Event<'_>> {
    let mut out = Vec::new();
    for stmt in stmts {
        match &stmt.kind {
            S::Let(id, val) => {
                expr(val, &mut out);
                out.push(Event::Bind(Slot::Local(*id), source(val)));
            }
            S::Assign { target, op, value } => {
                if let E::Var(id) = target.kind
                    && op.is_none()
                {
                    expr(value, &mut out);
                    out.push(Event::Bind(Slot::Local(id), source(value)));
                } else {
                    expr(target, &mut out);
                    expr(value, &mut out);
                    if op.is_none()
                        && let Some(path) = owner(target)
                    {
                        out.push(Event::Overwrite(path));
                    }
                }
            }
            S::Expr(x) | S::Value(x) => expr(x, &mut out),
            S::IfErr {
                cond, then, els, ..
            } => error_paths(cond, block(then), block(els), &mut out),
            S::If {
                cond, then, els, ..
            } => {
                expr(cond, &mut out);
                if let E::Bool(value) = cond.kind {
                    out.extend(block(if value { then } else { els }));
                } else {
                    out.push(Event::Branch(vec![block(then), block(els)]));
                }
            }
            S::While { cond, .. } if matches!(cond.kind, E::Bool(false)) => {}
            S::While { cond, body, .. } => {
                let mut iteration = Vec::new();
                expr(cond, &mut iteration);
                if !matches!(cond.kind, E::Bool(true)) {
                    iteration.push(Event::Branch(vec![vec![Event::Break], Vec::new()]));
                }
                iteration.extend(block(body));
                out.push(Event::Loop {
                    body: iteration,
                    repeats: true,
                });
            }
            S::For { lo, hi, body, .. } => {
                expr(lo, &mut out);
                expr(hi, &mut out);
                if matches!((&lo.kind, &hi.kind), (E::Int(lo), E::Int(hi)) if lo >= hi) {
                    continue;
                }
                let once = matches!((&lo.kind, &hi.kind), (E::Int(lo), E::Int(hi)) if lo.checked_add(1) == Some(*hi));
                let mut iteration = Vec::new();
                if !once {
                    iteration.push(Event::Branch(vec![vec![Event::Break], Vec::new()]));
                }
                iteration.extend(block(body));
                out.push(Event::Loop {
                    body: iteration,
                    repeats: !once,
                });
            }
            S::ForEach {
                elem, seq, body, ..
            } => {
                expr(seq, &mut out);
                if matches!(seq.kind, E::EmptySlice) || matches!(seq.ty, Type::Array(_, 0)) {
                    continue;
                }
                let once = matches!(seq.ty, Type::Array(_, 1));
                let mut iteration = Vec::new();
                if !once {
                    iteration.push(Event::Branch(vec![vec![Event::Break], Vec::new()]));
                }
                let saved = Slot::Iteration(*elem);
                out.push(Event::Bind(saved, source(seq)));
                iteration.push(Event::Read(saved, seq.span));
                iteration.extend(block(body));
                out.push(Event::Loop {
                    body: iteration,
                    repeats: !once,
                });
                out.push(Event::Bind(saved, None));
            }
            S::Return(x) => {
                if let Some(x) = x {
                    expr(x, &mut out);
                }
                out.push(Event::Return);
            }
            S::Break => out.push(Event::Break),
            S::Continue => out.push(Event::Continue),
            S::Block(stmts) => out.extend(block(stmts)),
            S::SetSafety(_) | S::Defer(_) | S::ErrDefer(_) => {}
        }
    }
    out
}

struct Call<'a> {
    name: &'a str,
    arguments: &'a [Option<Owner>],
}

fn unconditional_calls<'a>(events: &'a [Event<'a>], out: &mut Vec<Call<'a>>) {
    for event in events {
        match event {
            Event::Call(name, arguments, _) if arguments.iter().any(Option::is_some) => {
                out.push(Call { name, arguments })
            }
            Event::Branch(_)
            | Event::Loop { .. }
            | Event::Return
            | Event::Break
            | Event::Continue
            | Event::Overwrite(_) => break,
            _ => {}
        }
    }
}

type Effects<'a> = HashMap<&'a str, (&'a [VarId], Vec<Call<'a>>)>;

fn relative<'a>(base: &Owner, path: &'a Owner) -> Option<&'a [usize]> {
    (base.root == path.root)
        .then(|| path.fields.strip_prefix(base.fields.as_slice()))
        .flatten()
}

fn may_grow<'a>(effects: &Effects<'a>, name: &'a str, arg: usize, fields: &[usize]) -> bool {
    let mut pending = vec![(name, arg, fields)];
    let mut seen = HashSet::new();
    while let Some((name, arg, fields)) = pending.pop() {
        if !seen.insert((name, arg, fields)) {
            continue;
        }
        if arg == 0 && fields.is_empty() && matches!(list_method(name), Some("append" | "insert")) {
            return true;
        }
        if let Some((params, calls)) = effects.get(name) {
            let Some(root) = params.get(arg) else {
                continue;
            };
            for call in calls {
                for (i, actual) in call.arguments.iter().enumerate() {
                    if let Some(path) = actual
                        && path.root == *root
                        && let Some(rest) = fields.strip_prefix(path.fields.as_slice())
                    {
                        pending.push((call.name, i, rest));
                    }
                }
            }
        }
    }
    false
}

#[derive(Clone, PartialEq, Eq)]
struct View {
    owner: Owner,
    invalidated: Option<Span>,
}

type State = HashMap<Slot, Vec<View>>;

fn merge(target: &mut Option<State>, incoming: State) {
    match target {
        None => *target = Some(incoming),
        Some(state) => {
            for (var, views) in incoming {
                let known = state.entry(var).or_default();
                for view in views {
                    if !known.contains(&view) {
                        known.push(view);
                    }
                }
            }
        }
    }
}

#[derive(Default)]
struct Exits {
    breaks: Option<State>,
    continues: Option<State>,
}

struct Check<'a> {
    effects: &'a Effects<'a>,
    preserves_on_error: &'a HashSet<&'a str>,
    function: &'a FnDef,
}

impl Check<'_> {
    fn run(
        &self,
        events: &[Event],
        mut state: State,
        exits: &mut Exits,
    ) -> Result<Option<State>, Error> {
        for event in events {
            match event {
                Event::Read(var, at) => {
                    if let Some(changed) = state
                        .get(var)
                        .and_then(|v| v.iter().find_map(|v| v.invalidated))
                    {
                        let label = match var {
                            Slot::Local(id) => format!("`{}`", self.function.vars[*id].name),
                            Slot::Iteration(_) => "the iterator".to_string(),
                        };
                        return Err(Error::new(
                            E0131,
                            *at,
                            format!(
                                "{label} may point into stale List storage: the call at {}:{} can grow its List. Keep an index and call `items()` again after growth",
                                changed.line, changed.col
                            ),
                        ));
                    }
                }
                Event::Bind(var, source) => {
                    let views = match source {
                        Some(Source::Items(path)) => vec![View {
                            owner: path.clone(),
                            invalidated: None,
                        }],
                        Some(Source::Copy(id)) => {
                            state.get(&Slot::Local(*id)).cloned().unwrap_or_default()
                        }
                        None => Vec::new(),
                    };
                    state.values_mut().for_each(|vs| {
                        vs.retain(|v| Slot::Local(v.owner.root) != *var || v.invalidated.is_some())
                    });
                    if views.is_empty() {
                        state.remove(var);
                    } else {
                        state.insert(*var, views);
                    }
                }
                Event::Overwrite(path) => {
                    for views in state.values_mut() {
                        views.retain(|v| {
                            relative(path, &v.owner).is_none() || v.invalidated.is_some()
                        });
                    }
                }
                Event::FailedCall(name, ..) if self.preserves_on_error.contains(name) => {}
                Event::Call(name, args, at) | Event::FailedCall(name, args, at) => {
                    for view in state
                        .values_mut()
                        .flatten()
                        .filter(|v| v.invalidated.is_none())
                    {
                        for (i, arg) in args.iter().enumerate() {
                            if let Some(fields) =
                                arg.as_ref().and_then(|arg| relative(arg, &view.owner))
                                && may_grow(self.effects, name, i, fields)
                            {
                                view.invalidated = Some(*at);
                                break;
                            }
                        }
                    }
                }
                Event::Branch(paths) => {
                    let mut joined = None;
                    for path in paths {
                        if let Some(end) = self.run(path, state.clone(), exits)? {
                            merge(&mut joined, end);
                        }
                    }
                    let Some(next) = joined else {
                        return Ok(None);
                    };
                    state = next;
                }
                Event::Loop { body, repeats } => {
                    let mut back_edge = Some(state);
                    let mut local = Exits::default();
                    loop {
                        let entry = back_edge.clone().unwrap();
                        if let Some(end) = self.run(body, entry.clone(), &mut local)? {
                            if *repeats {
                                merge(&mut back_edge, end);
                            } else {
                                merge(&mut local.breaks, end);
                            }
                        }
                        if let Some(next) = local.continues.take() {
                            if *repeats {
                                merge(&mut back_edge, next);
                            } else {
                                merge(&mut local.breaks, next);
                            }
                        }
                        if back_edge.as_ref() == Some(&entry) {
                            break;
                        }
                    }
                    let Some(end) = local.breaks else {
                        return Ok(None);
                    };
                    state = end;
                }
                Event::Break => {
                    merge(&mut exits.breaks, state);
                    return Ok(None);
                }
                Event::Continue => {
                    merge(&mut exits.continues, state);
                    return Ok(None);
                }
                Event::Return => return Ok(None),
            }
        }
        Ok(Some(state))
    }
}

pub(crate) fn check(functions: &[FnDef]) -> Vec<Error> {
    if !functions
        .iter()
        .any(|f| list_method(&f.name) == Some("items"))
    {
        return Vec::new();
    }
    let mut preserves_on_error: HashSet<&str> = functions
        .iter()
        .filter(|f| matches!(list_method(&f.name), Some("append" | "insert")))
        .map(|f| f.name.as_str())
        .collect();
    let forwarders: Vec<_> = functions
        .iter()
        .filter_map(|f| Some((f.name.as_str(), forwarded_call(f)?)))
        .collect();
    loop {
        let count = preserves_on_error.len();
        for &(name, target) in &forwarders {
            if preserves_on_error.contains(target) {
                preserves_on_error.insert(name);
            }
        }
        if count == preserves_on_error.len() {
            break;
        }
    }
    let bodies: Vec<_> = functions.iter().map(|f| block(&f.body)).collect();
    let effects = functions
        .iter()
        .zip(&bodies)
        .map(|(f, events)| {
            let mut found = Vec::new();
            unconditional_calls(events, &mut found);
            (f.name.as_str(), (f.params.as_slice(), found))
        })
        .collect();
    functions
        .iter()
        .zip(&bodies)
        .filter_map(|(function, events)| {
            Check {
                effects: &effects,
                preserves_on_error: &preserves_on_error,
                function,
            }
            .run(events, State::new(), &mut Exits::default())
            .err()
        })
        .collect()
}
