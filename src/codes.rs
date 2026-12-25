//! Stable diagnostic codes.
//!
//! Every compile error carries one code (`E0001`, ...). This table is the
//! single source of truth: the code, a short title, an explanation, and a
//! complete program with the error together with its fixed version.
//! `aye explain <code>` prints an entry.
//!
//! Codes are stable: never renumber or reuse one. A new kind of error gets
//! the next free number at the end of the table.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Code(pub u16);

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "E{:04}", self.0)
    }
}

pub struct Info {
    pub code: Code,
    pub title: &'static str,
    /// What the error means and how to fix it.
    pub text: &'static str,
    /// A complete program with this error.
    pub wrong: &'static str,
    /// The same program, fixed.
    pub fix: &'static str,
}

macro_rules! codes {
    ($($name:ident = $num:literal { $title:literal, $text:literal, $wrong:literal, $fix:literal, })*) => {
        $(pub const $name: Code = Code($num);)*
        /// Every code, in numeric order.
        pub const ALL: &[Info] = &[$(Info { code: Code($num), title: $title, text: $text, wrong: $wrong, fix: $fix }),*];
        #[cfg(test)]
        const NAMES: &[&str] = &[$(stringify!($name)),*];
    };
}

/// The text `aye explain` prints for `code` (such as `E0012`).
pub fn explain(code: &str) -> Option<String> {
    let info = ALL.iter().find(|i| i.code.to_string() == code)?;
    let indent = |s: &str| {
        s.lines()
            .map(|l| {
                if l.is_empty() {
                    "\n".to_string()
                } else {
                    format!("    {l}\n")
                }
            })
            .collect::<String>()
    };
    // A retired code, or one not reported yet, has no examples: its
    // sections are left out, not printed empty.
    let mut out = format!("{}: {}\n\n{}\n", info.code, info.title, info.text);
    for (head, body) in [("Wrong", info.wrong), ("Fix", info.fix)] {
        if !body.is_empty() {
            out.push_str(&format!("\n{head}:\n\n{}", indent(body)));
        }
    }
    Some(out)
}

codes! {
E0001 = 1 {
    "unexpected character",
    "The source contains a character that is not part of Aye's syntax.",
    r#"pub fn main() {
    let x = 1 # 2
}
"#,
    r#"pub fn main() {
    let x = 1 + 2
}
"#,
}
E0002 = 2 {
    "semicolon",
    "Aye ends a statement at the end of the line (Go's rule). An explicit `;` is an error: remove it, and put each statement on its own line.",
    r#"pub fn main() {
    let x = 1;
}
"#,
    r#"pub fn main() {
    let x = 1
}
"#,
}
E0003 = 3 {
    "invalid number literal",
    "A number literal is malformed: a letter right after the digits, no digits after `0x`, or a value too large (integers up to 2^64-1, floats up to the f64 range).",
    r#"pub fn main() {
    let x = 12abc
}
"#,
    r#"pub fn main() {
    let x = 12
}
"#,
}
E0004 = 4 {
    "invalid string or character literal",
    "A string or character literal is not closed on its line, or a character literal (`'a'`) does not hold exactly one character. Use a string (`\"ab\"`) for more than one.",
    r#"pub fn main() {
    let c = 'ab'
}
"#,
    r#"pub fn main() {
    let s = "ab"
}
"#,
}
E0005 = 5 {
    "invalid escape sequence",
    "Only `\\n`, `\\t`, `\\r`, `\\0`, `\\\\`, `\\\"`, `\\'` and `\\xHH` (two hex digits) are escapes. To write a backslash, use `\\\\`.",
    r#"pub fn main() {
    @println("a\qb")
}
"#,
    r#"pub fn main() {
    @println("a\\qb")
}
"#,
}
E0006 = 6 {
    "syntax error",
    "The parser found a token it did not expect. The message says what was expected. A common cause is a missing `)`, `}` or `,` (a multi-line call or literal needs a trailing comma). Another language's `and`, `or` or `not` also ends here; write `&&`, `||` or `!`.",
    r#"pub fn main() {
    let x = (1 + 2
}
"#,
    r#"pub fn main() {
    let x = (1 + 2)
}
"#,
}
E0007 = 7 {
    "not yet supported",
    "The feature is part of Aye but not of the stage0 compiler yet, or the keyword is used where stage0 does not support it (`comptime` only marks a type parameter, `comptime T: type`; `where` follows a function's return type). Write the program without it.",
    r#"pub fn main() {
    comptime let x = 1
}
"#,
    r#"pub fn main() {
    let x = 1
}
"#,
}
E0008 = 8 {
    "`else` on a new line",
    "A newline after `}` ends the `if` statement, so `else` must be on the same line as the `}` that closes the `if` block.",
    r#"pub fn main() {
    let x = 1
    if x > 0 {
        @println("positive")
    }
    else {
        @println("not positive")
    }
}
"#,
    r#"pub fn main() {
    let x = 1
    if x > 0 {
        @println("positive")
    } else {
        @println("not positive")
    }
}
"#,
}
E0009 = 9 {
    "chained comparison",
    "Comparisons do not chain: `a < b < c` is an error. Combine two comparisons with `&&`.",
    r#"pub fn main() {
    let x = 2
    let ok = 1 < x < 3
}
"#,
    r#"pub fn main() {
    let x = 2
    let ok = 1 < x && x < 3
}
"#,
}
E0010 = 10 {
    "declaration inside a function",
    "`fn`, `struct`, `enum`, `error` and `extern` declarations are only allowed at the top level of a file. Move the declaration out of the function.",
    r#"pub fn main() {
    fn helper() {
    }
}
"#,
    r#"fn helper() {
}

pub fn main() {
    helper()
}
"#,
}
E0011 = 11 {
    "`extern fn` with a body that is not `pub`",
    "An `extern fn` without a body declares a C function. With a body, it is an Aye function exported to C under its own name, and it must be `pub extern fn`. Remove the body to declare a C function, or add `pub` to export the function.",
    r#"extern fn puts(s: [*]u8) i32 {
}

pub fn main() {
    puts("hi".ptr)
}
"#,
    r#"extern fn puts(s: [*]u8) i32

pub fn main() {
    puts("hi".ptr)
}
"#,
}
E0012 = 12 {
    "empty variant payload",
    "An enum variant without fields is written without braces: `Red`, not `Red {}`.",
    r#"enum Color { Red {}, Green }

pub fn main() {
}
"#,
    r#"enum Color { Red, Green }

pub fn main() {
}
"#,
}
E0013 = 13 {
    "missing initializer",
    "`let` and `var` always need an initial value (`= value`). There is no zero-initialization.",
    r#"pub fn main() {
    var x: i32
}
"#,
    r#"pub fn main() {
    var x: i32 = 0
}
"#,
}
E0014 = 14 {
    "builtin name redefined",
    "Primitive type names (`i32`, `u8`, `bool`, ...) and `true`, `false`, `null` cannot be used as the name of a declaration.",
    r#"struct u8 { a: i32 }

pub fn main() {
}
"#,
    r#"struct Byte { a: i32 }

pub fn main() {
}
"#,
}
E0015 = 15 {
    "duplicate definition",
    "A name is defined twice: two top-level declarations, two fields of one struct, two variants of one enum, or two errors of one error set. Rename or remove one.",
    r#"fn helper() {
}

fn helper() {
}

pub fn main() {
    helper()
}
"#,
    r#"fn helper() {
}

fn other() {
}

pub fn main() {
    helper()
}
"#,
}
E0016 = 16 {
    "shadowing",
    "A new binding cannot reuse a name that is already visible: a local of an enclosing block, a parameter, or a top-level name. Pick a different name.",
    r#"pub fn main() {
    let x = 1
    if x > 0 {
        let x = 2
        @println(x)
    }
}
"#,
    r#"pub fn main() {
    let x = 1
    if x > 0 {
        let y = 2
        @println(y)
    }
}
"#,
}
E0017 = 17 {
    "unknown type",
    "The name used as a type (or struct, enum or error set) is not declared. Check the spelling, or declare it at the top level.",
    r#"struct Point { x: i32, y: i32 }

fn show(p: Pont) {
}

pub fn main() {
}
"#,
    r#"struct Point { x: i32, y: i32 }

fn show(p: Point) {
}

pub fn main() {
}
"#,
}
E0018 = 18 {
    "undefined variable",
    "The name is not a variable or parameter visible here. Declare it with `let` or `var` first, or check the spelling.",
    r#"pub fn main() {
    @println(count)
}
"#,
    r#"pub fn main() {
    let count = 3
    @println(count)
}
"#,
}
E0019 = 19 {
    "undefined function",
    "No function with this name is declared. Check the spelling, or declare it (`fn name() { }`, or `extern fn` for a C function).",
    r#"pub fn main() {
    greet()
}
"#,
    r#"fn greet() {
    @println("hi")
}

pub fn main() {
    greet()
}
"#,
}
E0020 = 20 {
    "function that is not a value",
    "A top-level function is a value of type `fn(A, B) R`, but a generic function and a variadic C function are not: call them. A method is called on its value (`x.m()`) or as `Type.m(x)`.",
    r#"fn first(comptime T: type, a: T, b: T) T {
    return a
}

pub fn main() {
    let f = first
}
"#,
    r#"fn first(comptime T: type, a: T, b: T) T {
    return a
}

pub fn main() {
    let f = first(i64, 1, 2)
}
"#,
}
E0021 = 21 {
    "unknown builtin",
    "The builtins are `@print`, `@println`, `@expect`, `@expectEqual`, `@testAllocator`, `@sizeOf`, `@zeroed`, `@ptrCast` and `@link`.",
    r#"pub fn main() {
    @printf("hi")
}
"#,
    r#"pub fn main() {
    @println("hi")
}
"#,
}
E0022 = 22 {
    "wrong builtin arguments",
    "Each builtin takes fixed arguments. `@print(x)` takes one argument and `@println(x)` at most one (print several values with one `@print` each, or build the line with `std.text.Builder`); they print integers, floats, `bool` and `[]u8` strings (print the fields of a struct one by one). `@sizeOf(T)` and `@zeroed(T)` take a type, and `@ptrCast(T, p)` a type and a pointer.",
    r#"struct P { x: i32 }

pub fn main() {
    let p = P { x: 1 }
    @println(p)
}
"#,
    r#"struct P { x: i32 }

pub fn main() {
    let p = P { x: 1 }
    @println(p.x)
}
"#,
}
E0023 = 23 {
    "mismatched types",
    "A value has a different type than the one expected here. Aye has no implicit conversions: convert numbers with `as`, or change the declared type. `mut` can be dropped but never added: a `[]u8` (a string literal, say) is not a `[]mut u8`. If the value is only read, declare it `[]u8`; a `catch` on a `[]mut u8` result then takes a `[]u8` fallback (`let s: []u8 = f() catch \"none\"`).",
    r#"pub fn main() {
    let x: i32 = true
}
"#,
    r#"pub fn main() {
    let x: i32 = 1
}
"#,
}
E0024 = 24 {
    "integer literal out of range",
    "An integer literal does not fit in the type it is given. Use a larger type.",
    r#"pub fn main() {
    let b: u8 = 300
}
"#,
    r#"pub fn main() {
    let b: u16 = 300
}
"#,
}
E0025 = 25 {
    "invalid operand type",
    "The operator does not work on this type: arithmetic needs numbers (`%` and the wrapping operators need integers), unary `-` needs a signed integer or a float, and `!` needs `bool`. `==` and `!=` compare numbers, `bool`, pointers, enums without fields, structs whose fields all compare, and optionals of those; not slices (use `std.text.eql`), arrays or enums with fields (use `match`).",
    r#"pub fn main() {
    let n: u32 = 5
    let m = -n
}
"#,
    r#"pub fn main() {
    let n: u32 = 5
    let m = -(n as i64)
}
"#,
}
E0026 = 26 {
    "condition is not `bool`",
    "An `if` or `while` condition must be a `bool`. Compare explicitly (`x != 0`). For an optional, use `if x |v| { }` or `x != null`.",
    r#"pub fn main() {
    let x = 1
    if x {
        @println(x)
    }
}
"#,
    r#"pub fn main() {
    let x = 1
    if x != 0 {
        @println(x)
    }
}
"#,
}
E0027 = 27 {
    "capture on a non-optional",
    "`if x |v| { }` unwraps an optional (`?T`). The value is not optional, so there is nothing to unwrap: use it directly.",
    r#"pub fn main() {
    let x: i32 = 5
    if x |v| {
        @println(v)
    }
}
"#,
    r#"pub fn main() {
    let x: ?i32 = 5
    if x |v| {
        @println(v)
    }
}
"#,
}
E0028 = 28 {
    "invalid use of `null`",
    "Only optional types (`?T`) can be `null`. Without a type annotation the type of `null` is unknown: write `let x: ?T = null`.",
    r#"pub fn main() {
    let p = null
}
"#,
    r#"pub fn main() {
    let p: ?i32 = null
}
"#,
}
E0029 = 29 {
    "wrong number of arguments",
    "A function is called with more or fewer arguments than it has parameters. Aye has no default arguments.",
    r#"fn add(a: i32, b: i32) i32 {
    return a + b
}

pub fn main() {
    @println(add(1))
}
"#,
    r#"fn add(a: i32, b: i32) i32 {
    return a + b
}

pub fn main() {
    @println(add(1, 2))
}
"#,
}
E0030 = 30 {
    "expression has no value",
    "A call to a function without a return type produces no value, so it cannot be stored or used in an expression. Call it as a statement.",
    r#"fn hello() {
    @println("hello")
}

pub fn main() {
    let x = hello()
}
"#,
    r#"fn hello() {
    @println("hello")
}

pub fn main() {
    hello()
}
"#,
}
E0031 = 31 {
    "unused expression",
    "Only calls (and `match`, `try` and `catch`) can be statements. A computed value that is not used is probably a mistake: store it or remove it.",
    r#"pub fn main() {
    let x = 1
    x + 1
}
"#,
    r#"pub fn main() {
    let x = 1
    let y = x + 1
}
"#,
}
E0032 = 32 {
    "immutable binding",
    "A `let` binding (and a parameter, pattern variable or capture) cannot be assigned or borrowed with `&mut`. Declare it with `var`.",
    r#"pub fn main() {
    let x = 1
    x = 2
}
"#,
    r#"pub fn main() {
    var x = 1
    x = 2
}
"#,
}
E0033 = 33 {
    "write through a read-only pointer or slice",
    "Data behind a `*T` pointer or in a slice `[]T` is read-only. Use a `*mut T` (made with `&mut x`) to write through a pointer, and a `[]mut T` (from slicing a `var` array, or from `alloc.alloc`) to write slice elements.",
    r#"struct P { x: i32 }

fn reset(p: *P) {
    p.x = 0
}

pub fn main() {
    var p = P { x: 1 }
    reset(&p)
}
"#,
    r#"struct P { x: i32 }

fn reset(p: *mut P) {
    p.x = 0
}

pub fn main() {
    var p = P { x: 1 }
    reset(&mut p)
}
"#,
}
E0034 = 34 {
    "invalid assignment target",
    "Only variables, fields, array elements and data behind a `*mut` pointer can be assigned. `.len` and `.ptr` are read-only.",
    r#"pub fn main() {
    var xs = [2]i32{1, 2}
    xs.len = 3
}
"#,
    r#"pub fn main() {
    var xs = [2]i32{1, 2}
    xs[0] = 3
}
"#,
}
E0035 = 35 {
    "address of a temporary",
    "`&` (and slicing an array) needs a value stored in a variable or other place. Store the temporary in a variable first.",
    r#"fn one() i32 {
    return 1
}

pub fn main() {
    let p = &one()
}
"#,
    r#"fn one() i32 {
    return 1
}

pub fn main() {
    let v = one()
    let p = &v
}
"#,
}
E0036 = 36 {
    "dereference of a non-pointer",
    "`.*` dereferences a pointer (`*T` or `*mut T`). The value is not a pointer.",
    r#"pub fn main() {
    let x = 1
    let y = x.*
}
"#,
    r#"pub fn main() {
    let x = 1
    let p = &x
    let y = p.*
}
"#,
}
E0037 = 37 {
    "invalid cast",
    "`as` converts between numeric types, and from `bool` to an integer type (`false` is 0, `true` is 1). Other conversions are written out: a number becomes a `bool` with a comparison (`n != 0`), and a `bool` becomes a float through an integer (`(b as u8) as f64`). In a generic, a `T` converts with `as` (to and from numeric types) only with `where T: Integer`.",
    r#"pub fn main() {
    let n = 3
    let flag = n as bool
}
"#,
    r#"pub fn main() {
    let n = 3
    let flag = n != 0
}
"#,
}
E0038 = 38 {
    "unknown field",
    "The struct, variant or type has no field with this name. Check the declaration for the right name. Arrays have `.len`; slices have `.len` and `.ptr`.",
    r#"struct P { x: i32, y: i32 }

pub fn main() {
    let p = P { x: 1, y: 2 }
    @println(p.z)
}
"#,
    r#"struct P { x: i32, y: i32 }

pub fn main() {
    let p = P { x: 1, y: 2 }
    @println(p.y)
}
"#,
}
E0039 = 39 {
    "missing field in a literal",
    "A struct or variant literal must give every field a value, except a struct field that has a default value (`x: f64 = 0.0`).",
    r#"struct P { x: i32, y: i32 }

pub fn main() {
    let p = P { x: 1 }
}
"#,
    r#"struct P { x: i32, y: i32 }

pub fn main() {
    let p = P { x: 1, y: 0 }
}
"#,
}
E0040 = 40 {
    "field given twice",
    "A field appears twice in one struct literal or pattern. Give each field once.",
    r#"struct P { x: i32, y: i32 }

pub fn main() {
    let p = P { x: 1, x: 2 }
}
"#,
    r#"struct P { x: i32, y: i32 }

pub fn main() {
    let p = P { x: 1, y: 2 }
}
"#,
}
E0041 = 41 {
    "unknown variant",
    "The enum has no variant with this name. Check the enum declaration.",
    r#"enum Color { Red, Green }

pub fn main() {
    let c = Color.Purple
}
"#,
    r#"enum Color { Red, Green }

pub fn main() {
    let c = Color.Red
}
"#,
}
E0042 = 42 {
    "variant payload mismatch",
    "A variant with fields is written `E.V { field: value }` and matched with `.V { field }` or `.V { .. }`; a variant without fields (and an error) is written `E.V` and matched with `.V`.",
    r#"enum Shape {
    Circle { r: f32 }
    Dot
}

pub fn main() {
    let s = Shape.Circle
}
"#,
    r#"enum Shape {
    Circle { r: f32 }
    Dot
}

pub fn main() {
    let s = Shape.Circle { r: 1.0 }
}
"#,
}
E0043 = 43 {
    "cannot index or slice",
    "Only arrays (`[N]T`) and slices (`[]T`) can be indexed and sliced.",
    r#"pub fn main() {
    let x = 5
    let y = x[0]
}
"#,
    r#"pub fn main() {
    let xs = [1]i32{5}
    let y = xs[0]
}
"#,
}
E0044 = 44 {
    "signed index",
    "Indices and slice bounds must have an unsigned integer type, so they are never negative. Convert a signed value with `as usize`.",
    r#"pub fn main() {
    let xs = [3]i32{1, 2, 3}
    let i: i32 = 1
    @println(xs[i])
}
"#,
    r#"pub fn main() {
    let xs = [3]i32{1, 2, 3}
    let i: i32 = 1
    @println(xs[i as usize])
}
"#,
}
E0045 = 45 {
    "array literal length",
    "An array literal `[N]T{...}` must have exactly N elements; `[_]T{...}` takes its length from the elements. `[_]` is not a type: elsewhere the length is written, `[3]T`. A slice literal can only be empty, `[]T{}`.",
    r#"pub fn main() {
    let xs = [3]i32{1, 2}
}
"#,
    r#"pub fn main() {
    let xs = [3]i32{1, 2, 3}
}
"#,
}
E0046 = 46 {
    "non-integer range",
    "The bounds of `for i in lo..hi` must be integers of the same type.",
    r#"pub fn main() {
    for i in 0.0..1.0 {
    }
}
"#,
    r#"pub fn main() {
    for i in 0..10 {
    }
}
"#,
}
E0047 = 47 {
    "`break` or `continue` outside a loop",
    "`break` and `continue` work only inside `while` and `for`, and they cannot leave a `defer` block.",
    r#"pub fn main() {
    break
}
"#,
    r#"pub fn main() {
    while true {
        break
    }
}
"#,
}
E0048 = 48 {
    "`return` or `try` inside `defer`",
    "Deferred code runs while the function is already leaving; it cannot `return` or propagate an error with `try`. Handle errors in deferred code with `catch`.",
    r#"pub fn main() {
    defer {
        return
    }
}
"#,
    r#"pub fn main() {
    defer {
        @println("done")
    }
}
"#,
}
E0049 = 49 {
    "wrong return value",
    "`return` must give a value exactly when the function has a return type (for `E!T`, when T is not `void`). Add the return type, or add or remove the value. In a function without one (or with `E!void`), `return f()` is allowed when `f` returns nothing.",
    r#"fn f() {
    return 1
}

pub fn main() {
    f()
}
"#,
    r#"fn f() i32 {
    return 1
}

pub fn main() {
    f()
}
"#,
}
E0050 = 50 {
    "missing return",
    "A function with a return value cannot fall through. Return a value on each path that comes back; a final `while true` with no break targeting it never falls through.",
    r#"fn sign(x: i32) i32 {
    if x < 0 {
        return -1
    }
}

pub fn main() {
    @println(sign(5))
}
"#,
    r#"fn sign(x: i32) i32 {
    if x < 0 {
        return -1
    }
    return 1
}

pub fn main() {
    @println(sign(5))
}
"#,
}
E0051 = 51 {
    "invalid `main`",
    "A program needs `pub fn main()` with no parameters. It returns nothing, or an error union with `void` (`!void`); an error returned from `main` ends the program with status 1.",
    r#"fn main() {
}
"#,
    r#"pub fn main() {
}
"#,
}
E0052 = 52 {
    "type that is not C-compatible",
    "Types that cross into C need a C layout: the parameters and result of an `extern fn` (also of an exported `pub extern fn`), the fields of an `extern struct`, and the arguments after `...`. These are integers, floats, `bool`, pointers to C-compatible types (`*T`, `*mut T`, `[*]T`), optional pointers (`?*T`, `?[*]T`, `?fn(...)`), `extern struct`s, functions `fn(A) R` of C-compatible types, and arrays as fields. A slice is a pointer and a length: pass `s.ptr` (a `[*]T`) and `s.len`.",
    r#"extern fn strlen(s: []u8) usize

pub fn main() {
}
"#,
    r#"extern fn strlen(s: [*]u8) usize

pub fn main() {
}
"#,
}
E0053 = 53 {
    "recursive type",
    "A struct or enum that contains itself by value would have infinite size. Hold it through a pointer, such as `?*Node`.",
    r#"struct Node { value: i32, next: ?Node }

pub fn main() {
}
"#,
    r#"struct Node { value: i32, next: ?*Node }

pub fn main() {
}
"#,
}
E0054 = 54 {
    "empty enum or error set",
    "An enum needs at least one variant, and an error set at least one error.",
    r#"enum Empty {}

pub fn main() {
}
"#,
    r#"enum Empty { Only }

pub fn main() {
}
"#,
}
E0055 = 55 {
    "`match` on an unsupported type",
    "`match` works on enum values, error values and integers (also characters). Use `if` for other types.",
    r#"pub fn main() {
    let x = 0.5
    match x {
        _ => @println(x)
    }
}
"#,
    r#"pub fn main() {
    let x = 0.5
    if x == 0.5 {
        @println(x)
    }
}
"#,
}
E0056 = 56 {
    "non-exhaustive `match`",
    "A `match` must handle every variant of the enum, every error of the error set, or every value of the integer type. Add an arm for each missing one (the message lists them), or a `_` arm.",
    r#"enum Color { Red, Green }

fn name(c: Color) []u8 {
    return match c {
        .Red => "red"
    }
}

pub fn main() {
}
"#,
    r#"enum Color { Red, Green }

fn name(c: Color) []u8 {
    return match c {
        .Red => "red"
        .Green => "green"
    }
}

pub fn main() {
}
"#,
}
E0057 = 57 {
    "unreachable `match` arm",
    "An arm can never run: its variant, error or value is already matched by an earlier arm, or it comes after `_`. Remove it, or remove the value from the earlier arm.",
    r#"enum Color { Red, Green }

pub fn main() {
    let c = Color.Red
    match c {
        .Red => @println("red")
        .Green => @println("green")
        .Red => @println("again")
    }
}
"#,
    r#"enum Color { Red, Green }

pub fn main() {
    let c = Color.Red
    match c {
        .Red => @println("red")
        .Green => @println("green")
    }
}
"#,
}
E0058 = 58 {
    "pattern does not list every field",
    "A variant pattern names every field, or ends with `..` to ignore the rest.",
    r#"enum Shape { Rect { w: f32, h: f32 } }

fn width(s: Shape) f32 {
    return match s {
        .Rect { w } => w
    }
}

pub fn main() {
}
"#,
    r#"enum Shape { Rect { w: f32, h: f32 } }

fn width(s: Shape) f32 {
    return match s {
        .Rect { w, .. } => w
    }
}

pub fn main() {
}
"#,
}
E0059 = 59 {
    "block arm in a `match` value",
    "When a `match` produces a value, each arm is an expression, not a block, except `return`, `break` and `continue`, which leave and need no value. To run statements, use `match` as a statement and assign or return in the arms.",
    r#"enum Color { Red, Green }

fn code(c: Color) i32 {
    return match c {
        .Red => {
            1
        }
        .Green => 2
    }
}

pub fn main() {
}
"#,
    r#"enum Color { Red, Green }

fn code(c: Color) i32 {
    return match c {
        .Red => 1
        .Green => 2
    }
}

pub fn main() {
}
"#,
}
E0060 = 60 {
    "unknown error",
    "The error set has no error with this name. Check the `error` declaration, or add the error to it.",
    r#"error ParseError { Empty, InvalidDigit }

fn check(s: []u8) ParseError!void {
    if s.len == 0 {
        return ParseError.Missing
    }
}

pub fn main() {
}
"#,
    r#"error ParseError { Empty, InvalidDigit }

fn check(s: []u8) ParseError!void {
    if s.len == 0 {
        return ParseError.Empty
    }
}

pub fn main() {
}
"#,
}
E0061 = 61 {
    "unhandled error",
    "A call that returns an error union (`E!T`) cannot be used as a plain value or ignored. Handle the error: `try f()` passes it on to the caller, `f() catch |e| { ... }` handles it here, and `f() catch value` replaces it with a value.",
    r#"error E { Failed }

fn f() E!u32 {
    return 1
}

pub fn main() {
    let x = f()
}
"#,
    r#"error E { Failed }

fn f() E!u32 {
    return 1
}

pub fn main() {
    let x = f() catch 0
}
"#,
}
E0062 = 62 {
    "`try` outside an error-returning function",
    "`try` returns the error to the caller, so the function itself must return an error union (`E!T`, or `!T` for a non-`pub` function). Otherwise, handle the error with `catch`.",
    r#"error E { Failed }

fn f() E!u32 {
    return 1
}

fn g() u32 {
    return try f()
}

pub fn main() {
}
"#,
    r#"error E { Failed }

fn f() E!u32 {
    return 1
}

fn g() u32 {
    return f() catch 0
}

pub fn main() {
}
"#,
}
E0063 = 63 {
    "`try` or `catch` on a value that is not an error union",
    "`try` and `catch` work only on error unions (`E!T`). An optional (`?T`) is unwrapped with `if x |v| { }`; any other value needs neither.",
    r#"error E { Failed }

fn find() ?u32 {
    return null
}

fn f() E!u32 {
    let x = try find()
    return x
}

pub fn main() {
}
"#,
    r#"error E { Failed }

fn find() ?u32 {
    return null
}

fn f() E!u32 {
    if find() |x| {
        return x
    }
    return E.Failed
}

pub fn main() {
}
"#,
}
E0064 = 64 {
    "error not in the function's error set",
    "A function with an explicit error set `E!T` can return only errors of `E`, by `return` or `try`. Add the error to the set, merge sets with `error All = A || B`, or handle the error with `catch`.",
    r#"error ReadError { NotFound }
error ParseError { Empty }

fn read() ReadError!u32 {
    return ReadError.NotFound
}

fn parse() ParseError!u32 {
    return try read()
}

pub fn main() {
}
"#,
    r#"error ReadError { NotFound }
error ParseError { Empty }
error LoadError = ReadError || ParseError

fn read() ReadError!u32 {
    return ReadError.NotFound
}

fn parse() LoadError!u32 {
    return try read()
}

pub fn main() {
}
"#,
}
E0065 = 65 {
    "`pub` function with an inferred error set",
    "A `pub` function must spell out its error set (`E!T`), so that callers can see which errors to handle without reading its body. `!T` is only for functions that are not `pub` (and for `pub fn main() !void`).",
    r#"error E { Failed }

pub fn f() !u32 {
    return E.Failed
}

pub fn main() {
}
"#,
    r#"error E { Failed }

pub fn f() E!u32 {
    return E.Failed
}

pub fn main() {
}
"#,
}
E0066 = 66 {
    "error union outside a return type",
    "Error union types (`E!T`, `!T`) are only allowed as the return type of a function. Handle the error before storing or passing the value.",
    r#"error E { Failed }

fn show(x: E!u32) {
}

pub fn main() {
}
"#,
    r#"error E { Failed }

fn show(x: u32) {
}

pub fn main() {
}
"#,
}
E0067 = 67 {
    "`catch` or `orelse` block without a value",
    "When the call returns a value (`E!T` with T not `void`), a `catch` block gives the replacement value as its last line (`catch |e| { report(e); 0 }`), or leaves with `return`, `break`, `continue` or `unreachable` on every path. A block that ends with a statement, such as a call that returns nothing, does neither. A replacement value without statements is `catch <expression>`, for example `catch 0` or `catch |e| match e { ... }`. The same holds for an `orelse` block: `x orelse { log(); 0 }`, `x orelse { ... return }`, or `x orelse 0`. Only a `catch` used as a statement drops the value, so its block need not give one: `f() catch |e| { report(e) }`.",
    r#"error E { Failed }

fn f() E!u32 {
    return 1
}

pub fn main() {
    let x = f() catch |e| {
        @println("failed")
    }
}
"#,
    r#"error E { Failed }

fn f() E!u32 {
    return 1
}

pub fn main() {
    let x = f() catch |e| {
        @println("failed")
        0
    }
    @println(x)
}
"#,
}
E0068 = 68 {
    "`errdefer` in a function that cannot fail",
    "`errdefer` runs only when the function returns an error. In a function that does not return an error union it would never run: use `defer`.",
    r#"fn f() u32 {
    errdefer @println("cleanup")
    return 1
}

pub fn main() {
}
"#,
    r#"fn f() u32 {
    defer @println("cleanup")
    return 1
}

pub fn main() {
}
"#,
}
E0069 = 69 {
    "recursive inferred error set",
    "The error set of a `!T` function is inferred from its body, which is not possible when the function calls itself, directly or through other `!T` functions. Write the error set: `E!T`.",
    r#"error E { Zero }

fn count(n: u32) !u32 {
    if n == 0 {
        return E.Zero
    }
    return count(n - 1)
}

pub fn main() {
}
"#,
    r#"error E { Zero }

fn count(n: u32) E!u32 {
    if n == 0 {
        return E.Zero
    }
    return count(n - 1)
}

pub fn main() {
}
"#,
}
E0070 = 70 {
    "invalid error set",
    "The left side of `!` in `E!T` and every part of `error All = A || B` must be an error set (declared with `error`), and a merged set cannot be defined in terms of itself.",
    r#"error E { Failed }
enum Shape { Circle }
error All = E || Shape

pub fn main() {
}
"#,
    r#"error E { Failed }
error F { Lost }
error All = E || F

pub fn main() {
}
"#,
}
E0071 = 71 {
    "unknown method",
    "The type has no method with this name. Methods are the functions declared in a struct body; `dyn I` has the methods of interface `I`; `Allocator` has `create`, `destroy`, `alloc` and `free`, `General` and `Arena` have `init`, `allocator` and `deinit`, and `Arena` also has `reset`. Check the spelling, or declare the method in the struct.",
    r#"struct Counter {
    n: i32
}

pub fn main() {
    var c = Counter { n: 0 }
    c.bump()
}
"#,
    r#"struct Counter {
    n: i32

    fn bump(self: *mut Self) {
        self.n += 1
    }
}

pub fn main() {
    var c = Counter { n: 0 }
    c.bump()
}
"#,
}
E0072 = 72 {
    "interface not implemented",
    "A pointer to a struct converts to `dyn I` only when the struct has every method of interface `I`, with the same parameter and return types; no declaration is needed. A method that takes `self: *mut Self` needs a `*mut` pointer (`&mut x`) and an interface method declared with `self: *mut Self`.",
    r#"interface Shape {
    fn area(self: *Self) f64
}

struct Square {
    side: f64
}

fn show(s: dyn Shape) {
    @println(s.area())
}

pub fn main() {
    var sq = Square { side: 2.0 }
    show(&sq)
}
"#,
    r#"interface Shape {
    fn area(self: *Self) f64
}

struct Square {
    side: f64

    fn area(self: *Self) f64 {
        return self.side * self.side
    }
}

fn show(s: dyn Shape) {
    @println(s.area())
}

pub fn main() {
    var sq = Square { side: 2.0 }
    show(&sq)
}
"#,
}
E0073 = 73 {
    "invalid method receiver",
    "`x.f()` calls a method whose first parameter is `self: Self`, `self: *Self` or `self: *mut Self`; a function in a struct without such a parameter is called as `Type.f()`. An interface method must take `self: *Self` or `self: *mut Self` first.",
    r#"struct Counter {
    n: i32

    fn new() Self {
        return Self { n: 0 }
    }
}

pub fn main() {
    var c = Counter { n: 1 }
    let d = c.new()
}
"#,
    r#"struct Counter {
    n: i32

    fn new() Self {
        return Self { n: 0 }
    }
}

pub fn main() {
    let d = Counter.new()
}
"#,
}
E0074 = 74 {
    "type used as a value",
    "A type name appears where a value is expected. Write a value of the type instead, such as a struct literal `Node { ... }`. `alloc.create` takes the initial value: `alloc.create(Node { ... })`, not `alloc.create(Node)`.",
    r#"struct Point { x: i32, y: i32 }

pub fn main() {
    let p = Point
}
"#,
    r#"struct Point { x: i32, y: i32 }

pub fn main() {
    let p = Point { x: 0, y: 0 }
}
"#,
}
E0075 = 75 {
    "test builtin outside a `test` block",
    "`@testAllocator()` is the leak-checked allocator of a `test` block, so it can only be used in one. Other functions take an `Allocator` parameter; pass it the test allocator.",
    r#"import std.mem.AllocError

fn make(n: i64) AllocError!*mut i64 {
    return @testAllocator().create(n)
}

test "make" {
    let p = try make(1)
}
"#,
    r#"import std.mem.AllocError
import std.mem.Allocator

fn make(alloc: Allocator, n: i64) AllocError!*mut i64 {
    return alloc.create(n)
}

test "make" {
    let alloc = @testAllocator()
    let p = try make(alloc, 1)
    defer alloc.destroy(p)
}
"#,
}
E0076 = 76 {
    "invalid generic declaration",
    "A `comptime` parameter has type `type` (`comptime T: type`); stage0 has no other compile-time values. A type function (returning `type`) takes only `comptime` parameters. Top-level functions and methods have them (a generic method, `fn map(self: *Self, comptime U: type, f: fn(T) U) Box(U)`); interface methods do not, since a `dyn` call has one function per method. A `where` constraint names a `comptime` parameter and an interface (`where T: Shape`). A generic function or method spells out its error set (`E!T`).",
    r#"fn first(comptime n: i64, xs: []i64) i64 {
    return xs[0]
}

pub fn main() {
}
"#,
    r#"fn first(comptime T: type, xs: []T) T {
    return xs[0]
}

pub fn main() {
}
"#,
}
E0077 = 77 {
    "invalid type function",
    "The body of a type function (a function that returns `type`) is a single `return struct { ... }`. The struct's fields and methods can use the `comptime` parameters, and `Self` names the struct. An anonymous `struct { ... }` is allowed nowhere else; declare a named struct with `struct Name { ... }`.",
    r#"fn Box(comptime T: type) type {
    let size = 1
    return struct {
        value: T
    }
}

pub fn main() {
}
"#,
    r#"fn Box(comptime T: type) type {
    return struct {
        value: T
    }
}

pub fn main() {
}
"#,
}
E0078 = 78 {
    "type parameter used without a constraint",
    "A generic is checked once, where it is defined, with its `comptime` types unknown. A value of such a type `T` can be moved, copied and pointed to, but it has no fields, operators or methods. A method can be called when a constraint `where T: I` names an interface `I` that declares it; every instantiation must then implement `I`.",
    r#"interface Area {
    fn area(self: *Self) f64
}

fn total(comptime T: type, items: []T) f64 {
    var sum = 0.0
    for i in 0..items.len {
        sum += items[i].area()
    }
    return sum
}

pub fn main() {
}
"#,
    r#"interface Area {
    fn area(self: *Self) f64
}

fn total(comptime T: type, items: []T) f64 where T: Area {
    var sum = 0.0
    for i in 0..items.len {
        sum += items[i].area()
    }
    return sum
}

pub fn main() {
}
"#,
}
E0079 = 79 {
    "unsatisfied `where` constraint",
    "A generic is instantiated with a type that does not implement the interface of one of its `where` constraints, or with a type that is not an integer type for the built-in `where T: Integer`. Give the type the missing method, with the interface's signature, or use another type. A generic that instantiates another one with its own parameter needs the same constraint on that parameter.",
    r#"interface Area {
    fn area(self: *Self) f64
}

struct Square {
    side: f64
}

fn twice(comptime T: type, x: T) f64 where T: Area {
    return x.area() * 2.0
}

pub fn main() {
    let a = twice(Square, Square { side: 2.0 })
}
"#,
    r#"interface Area {
    fn area(self: *Self) f64
}

struct Square {
    side: f64

    fn area(self: *Self) f64 {
        return self.side * self.side
    }
}

fn twice(comptime T: type, x: T) f64 where T: Area {
    return x.area() * 2.0
}

pub fn main() {
    let a = twice(Square, Square { side: 2.0 })
}
"#,
}
E0080 = 80 {
    "invalid type arguments",
    "A type function names a type only with its arguments, `Box(i64)`, and only a type function takes type arguments. The argument of a `comptime` parameter must be a type, and the number of arguments must match the parameters. A generic that instantiates itself with larger and larger type arguments (`Nest(?T)` inside `Nest(T)`) would never end: instances nested more than 32 deep are an error.",
    r#"fn Box(comptime T: type) type {
    return struct {
        value: T
    }
}

fn unbox(b: Box) i64 {
    return 0
}

pub fn main() {
}
"#,
    r#"fn Box(comptime T: type) type {
    return struct {
        value: T
    }
}

fn unbox(b: Box(i64)) i64 {
    return b.value
}

pub fn main() {
}
"#,
}
E0081 = 81 {
    "unknown module",
    "`import a.b` finds the module `a.b` in the directory `a/b` next to the root module (std is built in), and a path `m.name` needs an item or submodule `name` of the module `m`. A module that is used must be imported in the file: `import std` makes `std.fs.open` available, `import std.fs` makes `fs.open` available. For a std module that does not exist (`std.io`, `std.string`), the message lists the std modules, and names the one it is close to (`std.tex` for `std.text`).",
    r#"import std

pub fn main() {
    let out = std.files.stdout()
}
"#,
    r#"import std

pub fn main() {
    let out = std.fs.stdout()
}
"#,
}
E0082 = 82 {
    "item is not `pub`",
    "Only `pub` items of a module (functions, structs, enums, error sets, interfaces, and methods) can be used from another module. Fields and variants are visible wherever their type is. Declare the item `pub` in its module.",
    r#"// file: main.aye
import util

pub fn main() {
    @println(util.twice(2))
}

// file: util/util.aye
fn twice(x: i64) i64 {
    return 2 * x
}
"#,
    r#"// file: main.aye
import util

pub fn main() {
    @println(util.twice(2))
}

// file: util/util.aye
pub fn twice(x: i64) i64 {
    return 2 * x
}
"#,
}
E0083 = 83 {
    "import cycle",
    "Modules cannot import each other, directly or through other modules. Move what both modules need into a third module that both import. The root module (the directory or file given to `aye`) cannot be imported at all: it imports every other module, directly or not, so code that a module and the root both need goes into a module of its own.",
    r#"// file: main.aye
import a

pub fn main() {
    a.f()
}

// file: a/a.aye
import b

pub fn f() {
    b.g()
}

pub fn h() {
}

// file: b/b.aye
import a

pub fn g() {
    a.h()
}
"#,
    r#"// file: main.aye
import a

pub fn main() {
    a.f()
}

// file: a/a.aye
import b

pub fn f() {
    b.g()
}

// file: b/b.aye
pub fn g() {
    h()
}

pub fn h() {
}
"#,
}
E0084 = 84 {
    "std name used without an import",
    "`Allocator` and `AllocError` are in `std.mem`, and `General` and `Arena` in `std.heap`. Import the name (`import std.mem.Allocator`) or write its path after `import std` (`std.heap.General.init()`). The fix-it adds the import.",
    r#"fn make(alloc: Allocator) AllocError!*mut i64 {
    return alloc.create(1 as i64)
}

pub fn main() {
}
"#,
    r#"import std.mem.AllocError
import std.mem.Allocator

fn make(alloc: Allocator) AllocError!*mut i64 {
    return alloc.create(1 as i64)
}

pub fn main() {
}
"#,
}
E0085 = 85 {
    "module used as a value or type",
    "A module name is not a value, a type or a function: use one of its items, `std.fs.stdout()`. A path goes through modules only: in `a.b.C`, `a` and `a.b` are modules.",
    r#"import std

pub fn main() {
    let fs = std.fs
}
"#,
    r#"import std

pub fn main() {
    let out = std.fs.stdout()
}
"#,
}
E0086 = 86 {
    "invalid `std.log` format",
    "`std.log.err(format, args...)`, `std.log.info(...)` and `std.log.line(...)` take a string literal (or a constant `let NAME = \"...\"`) and one argument for each `{}` in it. An argument is an integer, a float, a `bool`, a `[]u8` or an error value (printed as its name).",
    r#"import std

pub fn main() {
    std.log.info("{} of {}", 3)
}
"#,
    r#"import std

pub fn main() {
    std.log.info("{} of {}", 3, 4)
}
"#,
}
E0087 = 87 {
    "bitwise operators mixed without parentheses",
    "`&`, `|` and `^` have the same precedence and cannot be mixed in one expression without parentheses, so that `a & b | c` is never misread. Add parentheses to say which operator applies first. Shifts (`<< >>`) bind tighter than `& | ^` and need none.",
    r#"fn f(a: u32, b: u32, c: u32) u32 {
    return a & b | c
}

pub fn main() {
}
"#,
    r#"fn f(a: u32, b: u32, c: u32) u32 {
    return (a & b) | c
}

pub fn main() {
}
"#,
}
E0088 = 88 {
    "pattern does not fit the `match`",
    "A `match` on an enum or an error takes `.Name` patterns, and a `match` on an integer takes integer and character patterns (`1`, `'a'`, `'a'..='z'`). A range pattern must not be empty: its start is not larger than its end.",
    r#"pub fn main() {
    let c: u8 = 'x'
    match c {
        'z'..='a' => @println("letter")
        _ => @println("other")
    }
}
"#,
    r#"pub fn main() {
    let c: u8 = 'x'
    match c {
        'a'..='z' => @println("letter")
        _ => @println("other")
    }
}
"#,
}
E0089 = 89 {
    "global initializer is not a constant",
    "A top-level `let` or `var` is initialized when the program is compiled, so its value is built from literals, other `let` constants, operators, `as` casts, array, struct and enum literals, and a call with such arguments to a function whose body is one `return` of such a value built from its parameters (`Mutex.init()`, `Buffer.init(16)`); calls nest at most 16 deep. Other calls (a function with a loop, a `var` or more than one statement) and `var` globals cannot be used, the arithmetic must not overflow, and a constant cannot be defined in terms of itself. Set other values at run time, in a function.",
    r#"fn start(n: i64) i64 {
    var total: i64 = 0
    for i in 0..n {
        total += i
    }
    return total
}

var counter: i64 = start(5)

pub fn main() {
    @println(counter)
}
"#,
    r#"var counter: i64 = 10

pub fn main() {
    @println(counter)
}
"#,
}
E0090 = 90 {
    "`for` over a value that is not a sequence",
    "`for x in seq` walks an array or a slice; `for i in lo..hi` counts. Write a range to count to a number.",
    r#"pub fn main() {
    let n: usize = 3
    for i in n {
        @println(i)
    }
}
"#,
    r#"pub fn main() {
    let n: usize = 3
    for i in 0..n {
        @println(i)
    }
}
"#,
}
E0091 = 91 {
    "variadic function that is not a C function",
    "Only a C function, declared with `extern fn` and no body, can be variadic: `...` is its last parameter and follows at least one other, as in C (`extern fn printf(format: [*]u8, ...) i32`). An Aye function is not variadic: give it a slice.",
    r#"fn sum(first: i64, ...) i64 {
    return first
}

pub fn main() {
    @println(sum(1, 2, 3))
}
"#,
    r#"fn sum(xs: []i64) i64 {
    var t: i64 = 0
    for x in xs {
        t += x
    }
    return t
}

pub fn main() {
    let xs = [3]i64{1, 2, 3}
    @println(sum(xs[..]))
}
"#,
}
E0092 = 92 {
    "invalid `@ptrCast`",
    "`@ptrCast(T, p)` reads the pointer `p` as the pointer type `T`, a plain C cast; both are `*T`, `*mut T`, `[*]T`, a function type, or `?` of one. Function types convert to each other (`fn(*mut Job)` as `fn([*]u8)`, for a C callback) and to and from data pointers (the `void *` of `dlsym` or `eglGetProcAddress` as a header's `PFN...PROC`, a `?fn(...)`; null stays null). It cannot make a read-only `*T` writable, or an optional pointer non-optional: unwrap it first with `if p |v| { }`, or cast to the optional type. Numbers are converted with `as`.",
    r#"extern fn malloc(n: usize) ?[*]u8
extern fn free(p: ?[*]u8)

pub fn main() {
    let m = malloc(16)
    let words = @ptrCast([*]u32, m)
    words[0] = 1
    free(m)
}
"#,
    r#"extern fn malloc(n: usize) ?[*]u8
extern fn free(p: ?[*]u8)

pub fn main() {
    let m = malloc(16)
    if m |bytes| {
        let words = @ptrCast([*]u32, bytes)
        words[0] = 1
    }
    free(m)
}
"#,
}
E0093 = 93 {
    "`@zeroed` of a type without an all-zero value",
    "`@zeroed(T)` is the value whose bytes are all zero. Numbers, `bool`, optional pointers (`?*T`, `?[*]T`, `?fn(...)`), `extern struct`s made of them and arrays of these have one. A pointer that is not optional cannot be null, and an Aye struct is made with a literal: make the field optional, or write a literal.",
    r#"extern struct Node {
    value: i32
    next: *Node
}

pub fn main() {
    let n = @zeroed(Node)
}
"#,
    r#"extern struct Node {
    value: i32
    next: ?*Node
}

pub fn main() {
    let n = @zeroed(Node)
}
"#,
}
E0094 = 94 {
    "misplaced `@link`",
    "`@link(\"name\")` (and `@linkOptional(\"name\")`) names a C library to link with. It is a declaration: it stands at the top level of a file, and its string names a `pkg-config` package (whose flags are used), a library (`-lname`) or a macOS framework (`framework:Cocoa`). No other builtin can be used at the top level.",
    r#"extern fn cos(x: f64) f64

pub fn main() {
    @link("m")
    @println(cos(0.0))
}
"#,
    r#"@link("m")

extern fn cos(x: f64) f64

pub fn main() {
    @println(cos(0.0))
}
"#,
}
E0095 = 95 {
    "call of a value that is not a function",
    "Only a function value, of type `fn(A) R`, can be called. An optional function (`?fn(A) R`) is unwrapped first: `if f |g| { g(x) }`.",
    r#"fn hello() {
    @println("hello")
}

pub fn main() {
    var callback: ?fn() = null
    callback = hello
    callback()
}
"#,
    r#"fn hello() {
    @println("hello")
}

pub fn main() {
    var callback: ?fn() = null
    callback = hello
    if callback |f| {
        f()
    }
}
"#,
}
E0096 = 96 {
    "conflicting C function declarations",
    "A C function has one signature and at most one definition. Every `extern fn` that names it, in any module, must give it the same C signature (pointers are one C pointer type: `*T`, `*mut T`, `[*]T` and `?*T` are alike), and only one `pub extern fn` can export a name.",
    r#"// file: main.aye
import other

extern fn abs(x: i32) i32

pub fn main() {
    @println(abs(-3) + other.half(4))
}
// file: other/other.aye
extern fn abs(x: i64) i64

pub fn half(x: i32) i32 {
    return x / 2
}
"#,
    r#"// file: main.aye
import other

extern fn abs(x: i32) i32

pub fn main() {
    @println(abs(-3) + other.half(4))
}
// file: other/other.aye
extern fn abs(x: i32) i32

pub fn half(x: i32) i32 {
    return abs(x) / 2
}
"#,
}
E0097 = 97 {
    "field bindings in an arm with several patterns",
    "A `match` arm can list several variants, `.A, .B => ...`, but then it binds no fields: the variants have different fields. A variant with fields is listed as `.V { .. }` there. To use a field, match that variant in an arm of its own.",
    r#"enum Shape {
    Circle { r: i64 }
    Square { side: i64 }
    Dot
}

fn size(s: Shape) i64 {
    return match s {
        .Circle { r }, .Square { .. } => r
        .Dot => 0
    }
}

pub fn main() {
    @println(size(Shape.Dot))
}
"#,
    r#"enum Shape {
    Circle { r: i64 }
    Square { side: i64 }
    Dot
}

fn size(s: Shape) i64 {
    return match s {
        .Circle { r } => r
        .Square { .. }, .Dot => 0
    }
}

pub fn main() {
    @println(size(Shape.Dot))
}
"#,
}
E0098 = 98 {
    "`orelse` or `.?` on a value that is not optional",
    "`x orelse default` and `x.?` take the value out of an optional `?T`. On an error union `E!T` use `catch` (or `try`); a value that is not optional needs neither.",
    r#"fn first(xs: []i64) i64 {
    return xs[0]
}

pub fn main() {
    let xs = [_]i64{1, 2}
    let n = first(xs[..]) orelse 0
    @println(n)
}
"#,
    r#"fn first(xs: []i64) ?i64 {
    if xs.len == 0 {
        return null
    }
    return xs[0]
}

pub fn main() {
    let xs = [_]i64{1, 2}
    let n = first(xs[..]) orelse 0
    @println(n)
}
"#,
}
E0099 = 99 {
    "array length is not a constant integer",
    "The length of an array type, `[N]T`, is known when the program is compiled: an integer literal, a top-level `let` constant of an integer type (also `pub` in another module: `[mod.N]T`), or arithmetic on them. A local, a `var` global, a call, a float or a negative number cannot be a length. For a length known only at run time, allocate a slice: `alloc.alloc(value, n)`.",
    r#"pub fn main() {
    var n: usize = 4
    n += 1
    let buf = [n]u8{1, 2, 3, 4, 5}
    @println(buf.len)
}
"#,
    r#"let N = 5

pub fn main() {
    let buf = [N]u8{1, 2, 3, 4, 5}
    @println(buf.len)
}
"#,
}
E0100 = 100 {
    "`@hasLink` of a library the program does not link",
    "`@hasLink(\"name\")` is `true` when the program is built with the library `name`. It takes a string literal, and the library must be declared at the top level of some file with `@linkOptional(\"name\")` (linked only where it is installed) or `@link(\"name\")` (always linked, so `@hasLink` is always `true`). Check the spelling against the declaration.",
    r#"@linkOptional("libcurl")

pub fn main() {
    if @hasLink("curl") {
        @println("with libcurl")
    }
}
"#,
    r#"@linkOptional("libcurl")

pub fn main() {
    if @hasLink("libcurl") {
        @println("with libcurl")
    }
}
"#,
}
E0101 = 101 {
    "atomic operation on something that is not an integer",
    "`@atomicLoad(p)`, `@atomicStore(p, v)`, `@atomicAdd(p, v)`, `@atomicSub(p, v)` and `@atomicCas(p, expected, new)` read and write one integer that several threads share, through a pointer to it: `&x` to load, `&mut x` (a `var`, or a field through a `*mut`) for the others. Share other values through a `std.sync.Mutex`, or use `std.sync.Atomic(T)`.",
    r#"pub fn main() {
    var n: i64 = 0
    let old = @atomicAdd(n, 1)
    @println(old)
}
"#,
    r#"pub fn main() {
    var n: i64 = 0
    let old = @atomicAdd(&mut n, 1)
    @println(old)
}
"#,
}
E0102 = 102 {
    "`if` on an error union",
    "`if f() |v| { ... } else |e| { ... }` branches on an error union without leaving the function: the first block gets the value, the `else` block the error (for `E!void`, write `if f() { ... } else |e| { ... }`). The `else |e|` is required, since it is what handles the error, and it takes only an error union.",
    r#"error ParseError { Empty }

fn parse(s: []u8) ParseError!i64 {
    if s.len == 0 {
        return ParseError.Empty
    }
    return 1
}

pub fn main() {
    var n: i64 = 0
    if parse("") |v| {
        n = v
    }
    @println(n)
}
"#,
    r#"error ParseError { Empty }

fn parse(s: []u8) ParseError!i64 {
    if s.len == 0 {
        return ParseError.Empty
    }
    return 1
}

pub fn main() {
    var n: i64 = 0
    if parse("") |v| {
        n = v
    } else |e| {
        n = -1
    }
    @println(n)
}
"#,
}
E0103 = 103 {
    "a field's default value is not a constant",
    "A struct field can have a default value, `x: f64 = 0.0`, which a struct literal that leaves the field out gives it. The value is computed when the program is compiled, like a `let` constant: literals, `let` constants, operators, `as`, `@zeroed`, and array, struct and enum literals. A call is not allowed: initialize such a field in the literal (or in an `init` function).",
    r#"fn origin() f64 {
    return 0.0
}

struct Box {
    x: f64 = origin()
    w: f64 = 0.0
}

pub fn main() {
    let b = Box { w: 2.0 }
    @println(b.x + b.w)
}
"#,
    r#"let ORIGIN: f64 = 0.0

struct Box {
    x: f64 = ORIGIN
    w: f64 = 0.0
}

pub fn main() {
    let b = Box { w: 2.0 }
    @println(b.x + b.w)
}
"#,
}
E0104 = 104 {
    "union literal or field default",
    "An `extern union` is a C union: its fields share one piece of memory, so a literal sets exactly one of them, `Event { key: k }`, and its fields have no default values. Reading another field than the one written reads the same bytes as that field's type, as in C.",
    r#"extern struct Key {
    code: i32
}

extern struct Mouse {
    x: i32
    y: i32
}

extern union Event {
    key: Key
    mouse: Mouse
}

pub fn main() {
    let e = Event { key: Key { code: 1 }, mouse: Mouse { x: 0, y: 0 } }
    @println(e.key.code)
}
"#,
    r#"extern struct Key {
    code: i32
}

extern struct Mouse {
    x: i32
    y: i32
}

extern union Event {
    key: Key
    mouse: Mouse
}

pub fn main() {
    let e = Event { key: Key { code: 1 } }
    @println(e.key.code)
}
"#,
}
E0105 = 105 {
    "struct used as an `Allocator`",
    "A struct can be an `Allocator` (to give code that allocates a pool, a slab or a counting allocator) when it has two methods: `fn alloc(self: *mut Self, size: usize, align: usize) ?[*]u8` (null when out of memory) and `fn free(self: *mut Self, p: [*]u8, size: usize)`. The `Allocator` is made from a `*mut S`, written `&mut x`, where an `Allocator` is expected, like a `dyn`.",
    r#"import std.mem.Allocator

struct Counter {
    count: usize

    fn alloc(self: *mut Self, size: usize) ?[*]u8 {
        self.count += 1
        return null
    }
}

fn use(a: Allocator) {
}

pub fn main() {
    var c = Counter { count: 0 }
    use(&mut c)
}
"#,
    r#"import std.mem.Allocator

struct Counter {
    count: usize

    fn alloc(self: *mut Self, size: usize, align: usize) ?[*]u8 {
        self.count += 1
        return null
    }

    fn free(self: *mut Self, p: [*]u8, size: usize) {
    }
}

fn use(a: Allocator) {
}

pub fn main() {
    var c = Counter { count: 0 }
    use(&mut c)
}
"#,
}
E0106 = 106 {
    "`is` on a value that is not an enum",
    "`x is .V` tests whether the enum value `x` (or the enum that the pointer `x` points to) holds the variant `V`, without binding its fields: it is a `bool`. Only enums have variants; compare other values with `==` (error values too). To use the fields of the variant, `match` on it.",
    r#"error ParseError { Empty, Bad }

fn parse(s: []u8) ParseError!i64 {
    return ParseError.Empty
}

pub fn main() {
    let r = parse("") catch |e| {
        if e is .Empty {
            @println("empty")
        }
        return
    }
    @println(r)
}
"#,
    r#"error ParseError { Empty, Bad }

fn parse(s: []u8) ParseError!i64 {
    return ParseError.Empty
}

pub fn main() {
    let r = parse("") catch |e| {
        if e == ParseError.Empty {
            @println("empty")
        }
        return
    }
    @println(r)
}
"#,
}
E0107 = 107 {
    "a value that `@hash` cannot hash",
    "`@hash(x)` hashes exactly the values that `==` compares, so that equal values hash the same: integers, floats (`0.0` and `-0.0` alike), `bool`, pointers (by address), error values, enums without fields, optionals of those, and structs whose fields all hash. A slice, an array, a union or an enum with fields does not hash; for `[]u8` keys use `std.map.StrMap`, and for other keys hash a struct of the fields that identify the value. In a generic, `where T: Hash` gives `T` `==` and `@hash`.",
    r#"struct Name {
    text: []u8
}

pub fn main() {
    @println(@hash(Name { text: "a" }))
}
"#,
    r#"struct Name {
    id: u32
}

pub fn main() {
    @println(@hash(Name { id: 1 }) == @hash(Name { id: 1 }))
}
"#,
}
E0108 = 108 {
    "misplaced `@setSafety`",
    "`@setSafety(false)` turns off the runtime checks (overflow, bounds, division, shift, cast, `unreachable`) of the block it starts, and of the blocks inside it, as in `fast` mode; `@setSafety(true)` turns them back on in an inner block. It must be the first statement of a block, so that it covers the whole block, and its argument is `true` or `false` written out. It does not change the functions the block calls.",
    r#"fn sum(xs: []u8) u8 {
    var s: u8 = 0
    @setSafety(false)
    for x in xs {
        s +%= x
    }
    return s
}

pub fn main() {
    var xs = [2]u8{1, 2}
    @println(sum(xs[..]))
}
"#,
    r#"fn sum(xs: []u8) u8 {
    @setSafety(false)
    var s: u8 = 0
    for x in xs {
        s +%= x
    }
    return s
}

pub fn main() {
    var xs = [2]u8{1, 2}
    @println(sum(xs[..]))
}
"#,
}
E0109 = 109 {
    "invalid `simd` type or use",
    "`simd[N]T` is a vector of `N` lanes, where `N` is 2, 4, 8, 16, 32 or 64 and `T` is a number or `bool` (a mask). Its operators work lane by lane on two vectors of the same type: `+ - *` (integers wrap), `/` on float lanes, and comparisons, which give a mask `simd[N]bool`. Make a vector with a literal (`simd[4]f32{1.0, 2.0, 3.0, 4.0}`) or `@splat(simd[4]f32, x)`, read and write a lane with `v[i]`, and combine lanes with `@reduceAdd`, `@reduceMin`, `@reduceMax`, `@all`, `@any` and `@select`. A lane has no address: copy it out (`let x = v[i]`).",
    r#"pub fn main() {
    let v = simd[3]f32{1.0, 2.0, 3.0}
    @println(@reduceAdd(v))
}
"#,
    r#"pub fn main() {
    let v = simd[4]f32{1.0, 2.0, 3.0, 0.0}
    @println(@reduceAdd(v))
}
"#,
}
E0110 = 110 {
    "invalid `@downcast`",
    "`@downcast(*S, d)` turns the `dyn I` value `d` back into a pointer to its struct: a `?*S`, or `null` when `d` was made from another type. The first argument is `*S` or `*mut S` for a struct `S` that implements `I` (otherwise the result would always be `null`); the second is a `dyn`, not a `?dyn` (unwrap it first). `*mut S` needs one of `S`'s methods for `I` to take `self: *mut Self`: only then was the `dyn` surely made from `&mut x`, since a `dyn` of read-only methods can point to a `let` value. Use it where a library keeps only the `dyn` of the code that uses it (a host, a callback's context) and that code needs its own struct back.",
    r#"interface Host {
    fn finalize(self: *mut Self)
}

struct Page {
    title: []u8
}

pub fn main() {
    var p = Page { title: "home" }
}

fn pageOf(h: dyn Host) ?*mut Page {
    return @downcast(*mut Page, h)
}
"#,
    r#"interface Host {
    fn finalize(self: *mut Self)
}

struct Page {
    title: []u8

    fn finalize(self: *mut Self) {}
}

pub fn main() {
    var p = Page { title: "home" }
    let h: dyn Host = &mut p
    let back = pageOf(h) orelse return
    @println(back.title)
}

fn pageOf(h: dyn Host) ?*mut Page {
    return @downcast(*mut Page, h)
}
"#,
}
E0111 = 111 {
    "invalid `@embedFile`",
    "`@embedFile(\"path\")` is the bytes of a file as a `[]u8` constant, read when the program is compiled: a style sheet or a script kept as a file of its own, which its own tools can check. The argument is a string literal (a constant would hide which file the program depends on), and the path is relative to the directory of the source file that names it, so a module's files travel with it. An absolute path is refused, since the build would then depend on the machine. In a package from a URL archive, a path that leads out of the archive is refused too, since no hash pins those bytes. The file must exist and be a regular file.",
    r#"let NAME = "greeting.txt"
let GREETING = @embedFile(NAME)

pub fn main() {
    @print(GREETING)
}
"#,
    r#"// file: main.aye
let GREETING = @embedFile("greeting.txt")

pub fn main() {
    @print(GREETING)
}
// file: greeting.txt
hello
"#,
}
E0112 = 112 {
    "invalid `@cimport`",
    "`@cimport(\"header.h\", \"-Iinclude\", \"-DNAME=1\")` reads a C header with libclang and makes an Aye module of its declarations, which a top-level `let` names: `let c = @cimport(\"zlib.h\")`, then `c.deflate(...)` and `c.Z_OK`. It is a declaration, not a value, so it appears only as the whole value of a top-level `let`, which cannot be `pub`, have a type or be a `var`. The header and the flags are string literals. The flags are include directories (`-Idir`, relative to the source file), definitions (`-DNAME`, `-DNAME=value`, `-UNAME`), framework directories (`-Fdir`) and `-std=...`; the `pkg-config --cflags` of the module's `@link` libraries are added. `aye cimport header.h` prints the generated declarations.",
    r#"pub fn main() {
    let m = @cimport("math.h")
    @println(m.sqrt(2.0))
}
"#,
    r#"let m = @cimport("math.h")

pub fn main() {
    @println(m.sqrt(2.0))
}
"#,
}
E0113 = 113 {
    "C header cannot be imported",
    "libclang could not read the header of a `@cimport`: it is not found, or it has errors. A header is looked for next to the source file, then on the include path: the flags' `-I` directories, the `pkg-config --cflags` of the module's `@link` and `@linkOptional` libraries, the system's headers and Homebrew's. Check the name (`SDL2/SDL.h`, not `SDL.h`, unless an `-I` directory or `@link(\"sdl2\")` makes it findable), install the library's development headers, or add its directory with `\"-I/path/include\"`. For errors in the header, a definition it expects (`\"-DNAME=1\"`) may be missing; `aye cimport header.h` shows the same errors outside the program.",
    r#"let geo = @cimport("no_such_header.h")

pub fn main() {
    @println(1)
}
"#,
    r#"// file: main.aye
let geo = @cimport("point.h")

pub fn main() {
    let p = geo.Point { x: 1, y: 2 }
    @println(p.x + p.y)
}
// file: point.h
struct Point {
    int x;
    int y;
};
"#,
}
E0114 = 114 {
    "libclang not found",
    "`@cimport` reads C headers with libclang, which the compiler loads when it first needs it (the compiler itself does not depend on it), and it was not found. On macOS it comes with the Xcode command line tools (`xcode-select --install`): the compiler looks next to `xcrun --find clang`, in the command line tools and in Homebrew's `llvm`. On Linux, install libclang (`libclang-dev` or `clang` packages); the compiler asks `llvm-config --libdir` and looks in `/usr/lib/llvm-*/lib`. `LIBCLANG_PATH` (the library, or its directory) overrides the search. A header that was imported before is read from the cache (`~/.cache/aye/cimport`, or `$AYE_CACHE_DIR/cimport`) without libclang, as long as its files did not change. Without libclang, declare the C functions by hand with `extern fn` and `extern struct`, or check in what `aye cimport header.h` prints where libclang is installed as a module of its own and `import` it.",
    r#"// This program reports E0114 only where libclang is missing.
let m = @cimport("math.h")

pub fn main() {
    @println(m.sqrt(2.0))
}
"#,
    r#"extern fn sqrt(x: f64) f64

pub fn main() {
    @println(sqrt(2.0))
}
"#,
}
E0115 = 115 {
    "bad `extern` link name",
    "`extern(\"name\") fn` declares the C function `name` under the Aye name of the `fn`: the link name is a non-empty string literal, and the function has no body (a function with a body is exported to C under its own name).",
    r#"extern("") fn cAbs(x: i32) i32

pub fn main() {
    @println(cAbs(-1))
}
"#,
    r#"extern("abs") fn cAbs(x: i32) i32

pub fn main() {
    @println(cAbs(-1))
}
"#,
}
E0116 = 116 {
    "`@tagName` of a value without tags",
    "`@tagName(x)` gives the name of the tag of `x` as a `[]u8`: `x` is an error value, an `enum` value (the active variant, for a tagged union too). Any other value has no tag name.",
    r#"pub fn main() {
    @println(@tagName(3))
}
"#,
    r#"enum Color { Red, Green }

pub fn main() {
    @println(@tagName(Color.Green))
}
"#,
}
E0117 = 117 {
    "unknown target",
    "`--target` (of `aye build`, `run`, `test`, `emit-c` and `check`) names the machine the program is built for: `aarch64-macos`, `x86_64-macos`, `aarch64-linux`, `x86_64-linux`, `wasm32-wasip1` or `wasm32-freestanding`. Without it the target is the machine the compiler runs on. The WebAssembly targets need clang with the wasm32 backend and, for `wasm32-wasip1`, the WASI sysroot and resource directory (`AYE_WASI_SYSROOT` and `AYE_WASI_RESOURCE_DIR`, or Homebrew's `llvm`, `wasi-libc` and `wasi-runtimes`).",
    "aye build --target wasm32 hello.aye\n",
    "aye build --target wasm32-wasip1 hello.aye\n",
}
E0118 = 118 {
    "std module not available on this target",
    "The target has no `std.net` (or `http`, `process`, `thread`, `coro`, ...): `wasm32-wasip1` has no sockets, processes or threads, and `wasm32-freestanding` also no `fs` or `os`. An `import` of such a module is an error when the program is built, checked or emitted for that target (`--target`). Leave the import out, or build for a target that has the module.",
    r#"// Checked with --target wasm32-wasip1.
import std.net

pub fn main() {
    @println("hello")
}
"#,
    r#"// Checked with --target wasm32-wasip1.
pub fn main() {
    @println("hello")
}
"#,
}
E0119 = 119 {
    "aye.toml or aye.lock does not parse",
    "`aye.toml` (in the root module's directory) is a small subset of TOML: `#` comment lines, `name = \"app\"`, then `[deps]` with one line per dependency, `key = { path = \"../dir\" }` or `key = { url = \"https://example.com/x.tar.gz\" }`. Strings have no escapes. Another table, a dotted key, an array, a number, an unknown field, a dependency with both or neither of `path` and `url`, or a URL that is not an `https://` or `file://` URL of a `.tar.gz` or `.tgz` archive is an error. The message names the line.",
    r#"// file: aye.toml
name = "app"

[deps]
util = { git = "https://example.com/util" }
// file: main.aye
pub fn main() {
    @println("hello")
}
"#,
    r#"// file: aye.toml
name = "app"

[deps]
// file: main.aye
pub fn main() {
    @println("hello")
}
"#,
}
E0120 = 120 {
    "dependency key cannot be used",
    "The key of a dependency in `aye.toml` is the first name of its imports (`import util`), so it must be an identifier that is not a keyword and not `std`, and it must not be the name of a directory under the root module's directory (then `import util` would mean two things; the error is at the `import`). Rename the key.",
    r#"// file: aye.toml
name = "app"

[deps]
std = { path = "vendor/lib" }
// file: vendor/lib/lib.aye
pub fn one() i64 {
    return 1
}
// file: main.aye
pub fn main() {
    @println("hello")
}
"#,
    r#"// file: aye.toml
name = "app"

[deps]
lib = { path = "vendor/lib" }
// file: vendor/lib/lib.aye
pub fn one() i64 {
    return 1
}
// file: main.aye
pub fn main() {
    @println("hello")
}
"#,
}
E0121 = 121 {
    "dependency not available",
    "A dependency of `aye.toml` cannot be had: its `path` is not a directory (a relative `path` starts at the directory of `aye.toml`), a download or unpack fails, or a locked dependency is neither cached nor downloadable. Fix the path, or check the network and the cache directory the message names.",
    r#"// file: aye.toml
name = "app"

[deps]
lib = { path = "vendor/lib" }
// file: main.aye
pub fn main() {
    @println("hello")
}
"#,
    r#"// file: aye.toml
name = "app"

[deps]
lib = { path = "vendor/lib" }
// file: vendor/lib/lib.aye
pub fn one() i64 {
    return 1
}
// file: main.aye
import lib

pub fn main() {
    @println(lib.one())
}
"#,
}
E0122 = 122 {
    "downloaded archive does not match aye.lock",
    "`aye.lock` pins the SHA-256 of the archive of each URL dependency. The archive that was downloaded hashes to something else: the host changed the file, or the URL points elsewhere now. If the change is intended, delete that dependency's line in `aye.lock` and build again; the new hash is written.",
    r#"// file: aye.toml
name = "app"

[deps]
lib = { url = "file:///tmp/lib.tar.gz" }
// file: aye.lock
[deps]
lib = { url = "file:///tmp/lib.tar.gz", sha256 = "0000000000000000000000000000000000000000000000000000000000000000" }
// file: main.aye
pub fn main() {
    @println("hello")
}
"#,
    r#"// file: aye.toml
name = "app"

[deps]
lib = { url = "file:///tmp/lib.tar.gz" }
// file: main.aye
pub fn main() {
    @println("hello")
}
"#,
}
E0123 = 123 {
    "dependency with dependencies of its own (retired)",
    "Retired: since K4 a dependency may have `[deps]` of its own, at any depth. Inside a package, the first name of an `import` is `std`, one of that package's own keys, or one of its own directories; packages that depend on each other in a circle are E0130. Older versions reported E0123 for any dependency whose `aye.toml` had a non-empty `[deps]`; now path and URL dependencies at any depth are one package graph, and the app's `aye.lock` pins every URL package reached.",
    "",
    "",
}
E0124 = 124 {
    "`match` or `if` value where every arm leaves",
    "A `match` or `if` used as a value (such as `let v = match ...`) needs an arm or branch that gives a value. When every one ends in `return`, `break` or `continue`, it never produces one. Write the `match` or `if` as a statement, or give an arm a value.",
    r#"fn pick(n: i64) i64 {
    let v = match n {
        0 => {
            return 1
        }
        _ => {
            return 2
        }
    }
    return v
}

pub fn main() {
    @println(pick(0))
}
"#,
    r#"fn pick(n: i64) i64 {
    let v = match n {
        0 => {
            return 1
        }
        _ => 2,
    }
    return v
}

pub fn main() {
    @println(pick(0))
}
"#,
}
E0125 = 125 {
    "`noreturn` function that returns",
    "A function declared `noreturn` never comes back to its caller, so a call to it ends a block like `return`. Its body must not reach its end or a `return`: a `noreturn` call, `unreachable` or a `while true` loop with no break targeting it ends the path.",
    r#"fn die(msg: []u8) noreturn {
    @println(msg)
}

pub fn main() {
    die("bye")
}
"#,
    r#"import std.os

fn die(msg: []u8) noreturn {
    @println(msg)
    os.exit(1)
}

pub fn main() {
    die("bye")
}
"#,
}
E0126 = 126 {
    "`if` value without `else`",
    "An `if` used as a value (such as `let v = if ...`) must give a value whichever way the condition goes, so it needs a final `else`. Add one, or write the `if` as a statement.",
    r#"fn limit(n: i64) i64 {
    let v = if n > 10 { 10 }
    return v
}

pub fn main() {
    @println(limit(12))
}
"#,
    r#"fn limit(n: i64) i64 {
    let v = if n > 10 { 10 } else { n }
    return v
}

pub fn main() {
    @println(limit(12))
}
"#,
}
E0127 = 127 {
    "`if` value branch that is not one expression",
    "Each branch of an `if` used as a value holds one expression, or `return [value]`, `break` or `continue`, as the arms of a `match` used as a value do. A `let`, an assignment, several statements or an empty branch are not values. To run statements in a branch, write the `if` as a statement and assign the variable in each branch.",
    r#"fn limit(n: i64) i64 {
    let v = if n > 10 {
        @println("too big")
        10
    } else { n }
    return v
}

pub fn main() {
    @println(limit(12))
}
"#,
    r#"fn limit(n: i64) i64 {
    var v = n
    if n > 10 {
        @println("too big")
        v = 10
    }
    return v
}

pub fn main() {
    @println(limit(12))
}
"#,
}
E0128 = 128 {
    "capture in an `if` value",
    "An `if` used as a value cannot capture: `if x |v| { ... }` and `else |e| { ... }` are statements. To take the value of an optional or use a fallback, use `orelse`; for an error union, use `catch`. Otherwise write the `if` as a statement.",
    r#"fn get(o: ?i64) i64 {
    let v = if o |n| { n } else { 0 }
    return v
}

pub fn main() {
    @println(get(4))
}
"#,
    r#"fn get(o: ?i64) i64 {
    let v = o orelse 0
    return v
}

pub fn main() {
    @println(get(4))
}
"#,
}
E0129 = 129 {
    "a package from an archive uses a file outside it",
    "A package that came from a URL archive, or a package inside that archive, uses a file outside the archive. The archive's SHA-256 pins only the bytes inside it, so such a file would build with bytes that no hash pins. Paths are compared with symbolic links resolved. It is reported for a `path` dependency outside the archive, or an absolute one; an `aye.toml`, a module directory or a `.aye` file that leads out of the archive; a `@cimport` header or `-I`/`-F` flag outside the archive, a file that libclang opened outside the archive and the trusted include directories, or a header whose opened files cannot be verified because clang's dependency file is missing (`aye spec c`); and a `file://` dependency of a package fetched over `https://`. Vendor the files into the archive, or name the dependency by a URL of its own.",
    r#"// file: aye.toml
name = "app"

[deps]
lib = { url = "file:///tmp/lib.tar.gz" }
// file: lib.tar.gz/aye.toml
name = "lib"

[deps]
util = { path = "../util" }
// file: main.aye
import lib

pub fn main() {
    @println(lib.one())
}
"#,
    r#"// file: aye.toml
name = "app"

[deps]
lib = { url = "file:///tmp/lib.tar.gz" }
// file: lib.tar.gz/aye.toml
name = "lib"

[deps]
util = { path = "vendor/util" }
// file: lib.tar.gz/vendor/util/util.aye
pub fn two() i64 {
    return 2
}
// file: main.aye
import lib

pub fn main() {
    @println(lib.one())
}
"#,
}
E0130 = 130 {
    "packages form a cycle",
    "Packages depend on each other in a circle (or a dependency names the app's own directory), so none of them can be built first. The error is at the `[deps]` line that closes the circle, and the message shows it from the app. Move what the packages share into a package that both depend on, or merge them.",
    r#"// file: aye.toml
name = "app"

[deps]
a = { path = "vendor/a" }
// file: vendor/a/aye.toml
name = "a"

[deps]
b = { path = "../b" }
// file: vendor/a/a.aye
pub fn one() i64 {
    return 1
}
// file: vendor/b/aye.toml
name = "b"

[deps]
a = { path = "../a" }
// file: vendor/b/b.aye
pub fn two() i64 {
    return 2
}
// file: main.aye
pub fn main() {
    @println("hello")
}
"#,
    r#"// file: aye.toml
name = "app"

[deps]
a = { path = "vendor/a" }
// file: vendor/a/aye.toml
name = "a"

[deps]
b = { path = "../b" }
// file: vendor/a/a.aye
pub fn one() i64 {
    return 1
}
// file: vendor/b/aye.toml
name = "b"

[deps]
// file: vendor/b/b.aye
pub fn two() i64 {
    return 2
}
// file: main.aye
pub fn main() {
    @println("hello")
}
"#,
}
E0131 = 131 {
    "stale List storage",
    "A local slice or pointer into a List is used after a call that can grow the same List. Keep an index, then obtain the slice or pointer again after the call.",
    r#"import std.list.List
import std.testing

test "items after append" {
    var xs = List(i64).init(testing.allocator())
    defer xs.deinit()
    try xs.append(1)
    let items = xs.items()
    try xs.append(2)
    @expectEqual(1, items[0])
}
"#,
    r#"import std.list.List
import std.testing

test "items after append" {
    var xs = List(i64).init(testing.allocator())
    defer xs.deinit()
    try xs.append(1)
    try xs.append(2)
    let items = xs.items()
    @expectEqual(1, items[0])
}
"#,
}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver;

    #[test]
    fn codes_are_numbered_in_order() {
        for (i, info) in ALL.iter().enumerate() {
            assert_eq!(info.code.0 as usize, i + 1);
            assert_eq!(info.code.to_string(), NAMES[i]);
        }
    }

    /// Check an example. One with `// file: path` lines is several files:
    /// they are written to a new directory, and `main.aye` is checked.
    fn check(
        name: &str,
        text: &str,
        target: &'static driver::Target,
    ) -> Result<(), Vec<crate::diag::Diag>> {
        if !text.starts_with("// file: ") {
            let mut root = driver::Root::single(&format!("{name}.aye"), text);
            root.target = target;
            return driver::front_end(root, None).result.map(|_| ());
        }
        let dir = std::env::temp_dir().join(format!(
            "aye-codes-{}-{name}-{}",
            std::process::id(),
            text.len()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        // An example with a URL dependency names `file:///tmp/lib.tar.gz`:
        // that archive is made here, and the cache is inside `dir`. The
        // archive holds `lib.aye` and the example's files whose path starts
        // with `lib.tar.gz/`.
        let url = "file:///tmp/lib.tar.gz";
        let fetched = text.contains(url);
        let text = text.replace(url, &format!("file://{}/lib.tar.gz", dir.display()));
        let mut files = Vec::new();
        for part in text.split("// file: ").skip(1) {
            let (path, body) = part.split_once('\n').unwrap();
            let p = match path.strip_prefix("lib.tar.gz/") {
                Some(rel) => dir.join("src/lib").join(rel),
                None => dir.join(path),
            };
            files.push((p, body));
        }
        for (p, body) in files {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, body).unwrap();
        }
        if fetched {
            let src = dir.join("src/lib");
            std::fs::create_dir_all(&src).unwrap();
            std::fs::write(src.join("lib.aye"), "pub fn one() i64 {\n    return 1\n}\n").unwrap();
            let tar = std::process::Command::new("tar")
                .arg("-czf")
                .arg(dir.join("lib.tar.gz"))
                .arg("-C")
                .arg(dir.join("src"))
                .arg("lib")
                .status()
                .unwrap();
            assert!(tar.success());
        }
        let main = dir.join("main.aye");
        let mut root = driver::Root::load(main.to_str().unwrap()).unwrap();
        root.target = target;
        root.cache = Some(dir.join("cache"));
        let r = driver::front_end(root, None).result.map(|_| ());
        let _ = std::fs::remove_dir_all(&dir);
        r
    }

    /// Each wrong example reports its code, and each fix compiles.
    #[test]
    fn examples_are_accurate() {
        let libclang = crate::cimport::libclang_available();
        for info in ALL {
            // An entry with no wrong example is retired (E0123).
            if info.wrong.is_empty() {
                continue;
            }
            // `@cimport` needs libclang; E0114's wrong example reports it
            // only where libclang is missing.
            if info.code == E0114 && libclang || !libclang && info.fix.contains("@cimport") {
                continue;
            }
            // E0117's examples are command lines: the name after `--target`.
            if info.code == E0117 {
                let target = |cmd: &str| {
                    let name = cmd.split("--target ").nth(1).unwrap();
                    name.split_whitespace().next().unwrap().to_string()
                };
                assert!(driver::find_target(&target(info.wrong)).is_err());
                assert!(driver::find_target(&target(info.fix)).is_ok());
                continue;
            }
            // E0118's examples are checked for a target without `std.net`.
            let target = match info.code {
                E0118 => driver::find_target("wasm32-wasip1").unwrap(),
                _ => driver::host_target(),
            };
            match check("wrong", info.wrong, target) {
                Ok(_) => panic!("{}: the wrong example compiles", info.code),
                Err(ds) => assert!(
                    ds.iter().any(|d| d.code == info.code),
                    "{}: the wrong example reports {:?}",
                    info.code,
                    ds.iter().map(|d| d.to_string()).collect::<Vec<_>>()
                ),
            }
            if let Err(ds) = check("fix", info.fix, target) {
                panic!(
                    "{}: the fix does not compile: {:?}",
                    info.code,
                    ds.iter().map(|d| d.to_string()).collect::<Vec<_>>()
                );
            }
        }
    }

    #[test]
    fn explain_formats_an_entry() {
        let text = explain("E0002").unwrap();
        assert!(text.starts_with("E0002: semicolon\n\n"), "{text}");
        assert!(
            text.contains("Wrong:\n\n    pub fn main() {\n        let x = 1;\n    }\n"),
            "{text}"
        );
        assert!(explain("E9999").is_none());
    }

    #[test]
    fn explain_leaves_out_empty_sections() {
        let text = explain("E0123").unwrap();
        assert!(!text.contains("Wrong:") && !text.contains("Fix:"), "{text}");
        assert!(text.ends_with(".\n"), "{text:?}");
    }
}
