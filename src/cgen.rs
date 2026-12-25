//! C backend: turns OIR into a C translation unit for clang, which can also
//! be compiled as a header and several units (`Parts::split`).
//!
//! The generated C includes only freestanding headers (stdint/stddef/stdbool)
//! so user `extern fn` declarations never clash with libc headers. The
//! runtime reaches libc through asm-labelled aliases (`aye_rt_printf` ->
//! `printf`). An `extern fn` is declared from its Aye signature, and an
//! `extern struct` is a C struct with its fields in declaration order (as
//! every struct is), so the C layout is what the Aye declaration says; it
//! must match the library's. A function type is a `typedef` of a C function
//! pointer, and a `pub extern fn` is defined under its own name, not
//! `static`. Overflow, bounds, shift, division and cast checks are emitted
//! inline, as an `if` before the statement that needs them (OIR operands are
//! locals and constants, so a check can read them again), and overflow of
//! `+ - *` as `__builtin_add_overflow` into the destination: no function call
//! at `-O0`, and the `#line` of the statement. `fast` mode and
//! `@setSafety(false)` blocks leave them out (`AYE_CHECKS` is 0 in `fast`
//! mode, for the runtime's own checks).
//! `AYE_TRACE` (debug mode) keeps the error return trace that is printed when
//! `main` returns an error. `AYE_TRACK` (debug mode, or `--leak-check` in
//! any mode) turns on the leak, double-free and use-after-free checks of
//! `General`.
//!
//! In test mode the C `main` runs the test whose index is its argument.
//!
//! A source position reaches the runtime as two `int`s: the line, and the
//! column with the file's index in its upper 16 bits (`AYE_FILE`,
//! `AYE_COL`). A program may have as many files as `Span::file` counts.

use crate::ast::BinOp;
use crate::diag::Span;
use crate::oir::*;
use crate::sema::{ConstVal, FloatTy, IntTy, Intrinsic, Layout, LogPrefix, Type};
use std::collections::HashSet;
use std::fmt::Write;

const PRELUDE: &str = r#"#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>

/* Under AddressSanitizer a block in the debug free queue is poisoned, so
   that a read or write through a stale pointer to it is reported at once. */
#if defined(__SANITIZE_ADDRESS__)
#define AYE_ASAN 1
#elif defined(__has_feature)
#if __has_feature(address_sanitizer)
#define AYE_ASAN 1
#endif
#endif
#ifdef AYE_ASAN
void __asan_poison_memory_region(void const volatile *, size_t);
void __asan_unpoison_memory_region(void const volatile *, size_t);
#define AYE_ASAN_POISON(p, n) __asan_poison_memory_region(p, n)
#define AYE_ASAN_UNPOISON(p, n) __asan_unpoison_memory_region(p, n)
#else
#define AYE_ASAN_POISON(p, n) ((void)0)
#define AYE_ASAN_UNPOISON(p, n) ((void)0)
#endif

#ifdef AYE_COVERAGE
/* `--coverage` counts the edges of the Aye code, not of this runtime. */
#define AYE_RT static __attribute__((unused, no_sanitize("coverage")))
#else
#define AYE_RT static __attribute__((unused))
#endif
#define AYE_STR_(x) #x
#define AYE_STR(x) AYE_STR_(x)
#ifdef AYE_FREESTANDING
/* wasm32-freestanding: no libc. The host provides `env.aye_write(fd, ptr,
   len)` and `env.aye_abort()`; the runtime below stands in for the libc
   symbols that the prelude reaches through `AYE_SYM` (`aye_fs_*`) and for
   those that clang and std call by their own names (`memcpy`, `puts`).
   `main` becomes the export `aye_main`. */
#define AYE_SYM(n) "aye_fs_" n
#define main __attribute__((export_name("aye_main"))) aye_main
#define AYE_EXPORT(n) __attribute__((export_name(n)))
__attribute__((import_module("env"), import_name("aye_write"))) extern void aye_js_write(int, const void *, size_t);
__attribute__((import_module("env"), import_name("aye_abort"))) extern void aye_js_abort(void) __attribute__((noreturn));
void *aye_fs_memcpy(void *, const void *, size_t) __asm__("memcpy");
void *aye_fs_memmove(void *, const void *, size_t) __asm__("memmove");
void *aye_fs_memset(void *, int, size_t) __asm__("memset");
int aye_fs_memcmp_(const void *, const void *, size_t) __asm__("memcmp");
size_t aye_fs_strlen(const char *) __asm__("strlen");
int aye_fs_puts(const char *) __asm__("puts");
void *aye_fs_memcpy(void *d, const void *s, size_t n) {
    uint8_t *p = d;
    const uint8_t *q = s;
    while (n--) *p++ = *q++;
    return d;
}
void *aye_fs_memmove(void *d, const void *s, size_t n) {
    uint8_t *p = d;
    const uint8_t *q = s;
    if (p < q) while (n--) *p++ = *q++;
    else while (n--) p[n] = q[n];
    return d;
}
void *aye_fs_memset(void *d, int c, size_t n) {
    uint8_t *p = d;
    while (n--) *p++ = (uint8_t)c;
    return d;
}
int aye_fs_memcmp_(const void *a, const void *b, size_t n) {
    const uint8_t *p = a, *q = b;
    for (; n; n--, p++, q++) if (*p != *q) return *p - *q;
    return 0;
}
int aye_fs_memcmp(const void *a, const void *b, size_t n) { return aye_fs_memcmp_(a, b, n); }
size_t aye_fs_strlen(const char *s) {
    size_t n = 0;
    while (s[n]) n++;
    return n;
}
/* clang's overflow check of a 64-bit `*` calls compiler-rt's __multi3 */
__int128 __multi3(__int128 a, __int128 b) {
    uint64_t al = (uint64_t)a, ah = (uint64_t)((unsigned __int128)a >> 64);
    uint64_t bl = (uint64_t)b, bh = (uint64_t)((unsigned __int128)b >> 64);
    uint64_t a0 = al & 0xffffffff, a1 = al >> 32, b0 = bl & 0xffffffff, b1 = bl >> 32;
    uint64_t p00 = a0 * b0, p01 = a0 * b1, p10 = a1 * b0, p11 = a1 * b1;
    uint64_t mid = (p00 >> 32) + (p01 & 0xffffffff) + (p10 & 0xffffffff);
    uint64_t lo = (p00 & 0xffffffff) | (mid << 32);
    uint64_t hi = p11 + (p01 >> 32) + (p10 >> 32) + (mid >> 32) + al * bh + ah * bl;
    return (__int128)(((unsigned __int128)hi << 64) | lo);
}
int aye_fs_fflush(void *f) { return 0; }
void aye_fs_abort(void) { aye_js_abort(); }
void aye_fs_exit(int code) { __builtin_trap(); }
/* Blocks of 2^c bytes (c >= 4) after a 16-byte header, from a bump pointer
   that grows the memory by pages; a freed block goes on the list of its
   class and is reused as is. */
extern uint8_t __heap_base;
static uint8_t *aye_fs_brk, *aye_fs_end;
static void *aye_fs_lists[32];
void *aye_fs_malloc(size_t n) {
    unsigned c = 4;
    while (c < 31 && ((size_t)1 << c) < n) c++;
    if (((size_t)1 << c) < n) return 0;
    void *p = aye_fs_lists[c];
    if (p) {
        aye_fs_lists[c] = *(void **)p;
        return p;
    }
    if (!aye_fs_brk) {
        aye_fs_brk = (uint8_t *)(((size_t)&__heap_base + 15) & ~(size_t)15);
        aye_fs_end = (uint8_t *)(__builtin_wasm_memory_size(0) * 65536);
    }
    size_t total = ((size_t)1 << c) + 16;
    if ((size_t)(aye_fs_end - aye_fs_brk) < total) {
        size_t pages = (total - (size_t)(aye_fs_end - aye_fs_brk) + 65535) / 65536;
        if (__builtin_wasm_memory_grow(0, pages) == (size_t)-1) return 0;
        aye_fs_end += pages * 65536;
    }
    *(size_t *)aye_fs_brk = c;
    p = aye_fs_brk + 16;
    aye_fs_brk += total;
    return p;
}
void *aye_fs_calloc(size_t n, size_t m) {
    void *p = aye_fs_malloc(n * m);
    if (p) aye_fs_memset(p, 0, n * m);
    return p;
}
void aye_fs_free(void *p) {
    if (!p) return;
    size_t c = *(size_t *)((uint8_t *)p - 16);
    *(void **)p = aye_fs_lists[c];
    aye_fs_lists[c] = p;
}
/* the same allocator under its libc names, for `extern fn malloc` and C;
   also wasm exports, so a JS host can allocate */
AYE_EXPORT("malloc") void *aye_fs_malloc_c(size_t) __asm__("malloc");
AYE_EXPORT("free") void aye_fs_free_c(void *) __asm__("free");
AYE_EXPORT("calloc") void *aye_fs_calloc_c(size_t, size_t) __asm__("calloc");
AYE_EXPORT("realloc") void *aye_fs_realloc_c(void *, size_t) __asm__("realloc");
void *aye_fs_malloc_c(size_t n) { return aye_fs_malloc(n); }
void aye_fs_free_c(void *p) { aye_fs_free(p); }
void *aye_fs_calloc_c(size_t n, size_t m) {
    size_t total;
    if (__builtin_mul_overflow(n, m, &total)) return 0;
    void *p = aye_fs_malloc(total);
    if (p) aye_fs_memset(p, 0, total);
    return p;
}
void *aye_fs_realloc_c(void *p, size_t n) {
    if (!p) return aye_fs_malloc(n);
    size_t old = (size_t)1 << *(size_t *)((uint8_t *)p - 16);
    if (n <= old) return p;
    void *q = aye_fs_malloc(n);
    if (!q) return 0;
    aye_fs_memcpy(q, p, old);
    aye_fs_free(p);
    return q;
}
/* printf and dprintf: `%s %.*s %c %d %u %x %g %%` with `l` and `ll`,
   written to `env.aye_write` in pieces of at most 128 bytes. */
typedef struct {
    int fd;
    size_t n;
    char buf[128];
    char *dst; /* snprintf: into dst (cap bytes), counting what the whole text needs */
    size_t cap, total;
} aye_fs_out;
static void aye_fs_flush(aye_fs_out *o) {
    if (o->n) aye_js_write(o->fd, o->buf, o->n);
    o->n = 0;
}
static void aye_fs_put(aye_fs_out *o, const char *s, size_t n) {
    if (o->dst) {
        for (size_t i = 0; i < n && o->total + i + 1 < o->cap; i++) o->dst[o->total + i] = s[i];
        o->total += n;
        return;
    }
    if (n >= sizeof o->buf) {
        aye_fs_flush(o);
        aye_js_write(o->fd, s, n);
        return;
    }
    if (o->n + n > sizeof o->buf) aye_fs_flush(o);
    __builtin_memcpy(o->buf + o->n, s, n);
    o->n += n;
}
static void aye_fs_putu(aye_fs_out *o, unsigned long long v, unsigned base) {
    char t[24];
    int i = 24;
    do {
        t[--i] = "0123456789abcdef"[v % base];
        v /= base;
    } while (v);
    aye_fs_put(o, t + i, (size_t)(24 - i));
}
static double aye_fs_pow10(int e) {
    static const double p[] = {1e1, 1e2, 1e4, 1e8, 1e16, 1e32, 1e64, 1e128, 1e256};
    double r = 1;
    for (int i = 0; e; i++, e >>= 1) if (e & 1) r *= p[i];
    return r;
}
/* `%g`: six significant digits, no trailing zeros */
static void aye_fs_putg(aye_fs_out *o, double x) {
    if (x != x) return aye_fs_put(o, "nan", 3);
    if (x < 0 || (x == 0 && 1 / x < 0)) {
        aye_fs_put(o, "-", 1);
        x = -x;
    }
    if (x > 1.7976931348623157e308) return aye_fs_put(o, "inf", 3);
    if (x == 0) return aye_fs_put(o, "0", 1);
    int e = 0;
    if (x >= 10) {
        for (int k = 256; k; k >>= 1) if (x >= aye_fs_pow10(e + k)) e += k;
        x /= aye_fs_pow10(e);
    } else if (x < 1) {
        int m = 0;
        for (int k = 256; k; k >>= 1) if (x * aye_fs_pow10(m + k) < 10) m += k;
        x *= aye_fs_pow10(m);
        e = -m;
    }
    while (x >= 10) x /= 10, e++;
    while (x < 1) x *= 10, e--;
    uint64_t m = (uint64_t)(x * 1e5 + 0.5);
    if (m >= 1000000) {
        m = 100000;
        e++;
    }
    char d[6];
    for (int i = 5; i >= 0; i--, m /= 10) d[i] = (char)('0' + m % 10);
    int nd = 6;
    while (nd > 1 && d[nd - 1] == '0') nd--;
    char t[16];
    int n = 0;
    if (e < -4 || e >= 6) {
        t[n++] = d[0];
        if (nd > 1) t[n++] = '.';
        for (int i = 1; i < nd; i++) t[n++] = d[i];
        t[n++] = 'e';
        t[n++] = e < 0 ? '-' : '+';
        unsigned a = (unsigned)(e < 0 ? -e : e);
        if (a >= 100) t[n++] = (char)('0' + a / 100);
        t[n++] = (char)('0' + a / 10 % 10);
        t[n++] = (char)('0' + a % 10);
    } else if (e < 0) {
        t[n++] = '0';
        t[n++] = '.';
        for (int i = -e - 1; i > 0; i--) t[n++] = '0';
        for (int i = 0; i < nd; i++) t[n++] = d[i];
    } else {
        for (int i = 0; i <= e; i++) t[n++] = i < nd ? d[i] : '0';
        if (nd > e + 1) t[n++] = '.';
        for (int i = e + 1; i < nd; i++) t[n++] = d[i];
    }
    aye_fs_put(o, t, (size_t)n);
}
/* `%.Nf`: the value times 10^N rounded half up as an integer (so not
   exact at ties); `%g` text above 2^63 */
static void aye_fs_putf(aye_fs_out *o, double x, int prec) {
    if (x != x || x > 1.7976931348623157e308 || x < -1.7976931348623157e308) return aye_fs_putg(o, x);
    if (x < 0 || (x == 0 && 1 / x < 0)) {
        aye_fs_put(o, "-", 1);
        x = -x;
    }
    double scale = aye_fs_pow10(prec), s = x * scale + 0.5;
    if (prec > 40 || s >= 9.2e18) return aye_fs_putg(o, x);
    unsigned long long v = (unsigned long long)s, d = (unsigned long long)scale;
    aye_fs_putu(o, v / d, 10);
    if (!prec) return;
    aye_fs_put(o, ".", 1);
    char t[48];
    for (int i = prec - 1; i >= 0; i--, v /= 10) t[i] = (char)('0' + v % 10);
    aye_fs_put(o, t, (size_t)prec);
}
static void aye_fs_vformat(aye_fs_out *o, const char *f, __builtin_va_list ap) {
    for (; *f; f++) {
        if (*f != '%') {
            size_t n = 0;
            while (f[n] && f[n] != '%') n++;
            aye_fs_put(o, f, n);
            f += n - 1;
            continue;
        }
        f++;
        int prec = -1, l = 0;
        if (*f == '.') {
            f++;
            if (*f == '*') {
                prec = __builtin_va_arg(ap, int);
                f++;
            } else {
                for (prec = 0; *f >= '0' && *f <= '9'; f++) prec = prec * 10 + (*f - '0');
            }
        }
        while (*f == 'l') l++, f++;
        switch (*f) {
        case 's': {
            const char *s = __builtin_va_arg(ap, const char *);
            size_t n = 0;
            while ((prec < 0 || n < (size_t)prec) && s[n]) n++;
            aye_fs_put(o, s, n);
            break;
        }
        case 'c': {
            char c = (char)__builtin_va_arg(ap, int);
            aye_fs_put(o, &c, 1);
            break;
        }
        case 'd': {
            long long v = l > 1 ? __builtin_va_arg(ap, long long) : l ? __builtin_va_arg(ap, long) : __builtin_va_arg(ap, int);
            if (v < 0) aye_fs_put(o, "-", 1);
            aye_fs_putu(o, v < 0 ? 0ull - (unsigned long long)v : (unsigned long long)v, 10);
            break;
        }
        case 'u':
        case 'x': {
            unsigned long long v = l > 1 ? __builtin_va_arg(ap, unsigned long long) : l ? __builtin_va_arg(ap, unsigned long) : __builtin_va_arg(ap, unsigned);
            aye_fs_putu(o, v, *f == 'u' ? 10 : 16);
            break;
        }
        case 'g': aye_fs_putg(o, __builtin_va_arg(ap, double)); break;
        case 'f': aye_fs_putf(o, __builtin_va_arg(ap, double), prec < 0 ? 6 : prec); break;
        case '%': aye_fs_put(o, "%", 1); break;
        }
    }
    aye_fs_flush(o);
}
/* writes `size - 1` bytes at most and a NUL; returns the length the whole text needs */
int aye_fs_snprintf(char *, size_t, const char *, ...) __asm__("snprintf");
int aye_fs_snprintf(char *buf, size_t size, const char *f, ...) {
    aye_fs_out o = {.dst = buf, .cap = size};
    __builtin_va_list ap;
    __builtin_va_start(ap, f);
    aye_fs_vformat(&o, f, ap);
    __builtin_va_end(ap);
    if (size) buf[o.total < size ? o.total : size - 1] = 0;
    return (int)o.total;
}
int aye_fs_printf(const char *f, ...) {
    aye_fs_out o = {1, 0};
    __builtin_va_list ap;
    __builtin_va_start(ap, f);
    aye_fs_vformat(&o, f, ap);
    __builtin_va_end(ap);
    return 0;
}
int aye_fs_dprintf(int fd, const char *f, ...) {
    aye_fs_out o = {fd, 0};
    __builtin_va_list ap;
    __builtin_va_start(ap, f);
    aye_fs_vformat(&o, f, ap);
    __builtin_va_end(ap);
    return 0;
}
long aye_fs_write(int fd, const void *p, size_t n) {
    aye_js_write(fd, p, n);
    return (long)n;
}
int aye_fs_puts(const char *s) {
    aye_js_write(1, s, aye_fs_strlen(s));
    aye_js_write(1, "\n", 1);
    return 1;
}
/* small stdlib and string functions that programs declare with `extern fn` */
int aye_fs_abs(int) __asm__("abs");
long aye_fs_labs(long) __asm__("labs");
int aye_fs_abs(int x) { return x < 0 ? -x : x; }
long aye_fs_labs(long x) { return x < 0 ? -x : x; }
typedef struct {
    int quot, rem;
} aye_fs_div_t;
aye_fs_div_t aye_fs_div(int, int) __asm__("div");
aye_fs_div_t aye_fs_div(int a, int b) { return (aye_fs_div_t){a / b, a % b}; }
/* `inet_ntoa`: dotted quad of an address in network byte order, into a
   static buffer */
typedef struct {
    uint32_t addr;
} aye_fs_in_addr;
char *aye_fs_inet_ntoa(aye_fs_in_addr) __asm__("inet_ntoa");
char *aye_fs_inet_ntoa(aye_fs_in_addr a) {
    static char buf[16];
    char *p = buf;
    for (int i = 0; i < 4; i++) {
        unsigned v = (a.addr >> (8 * i)) & 255;
        if (v >= 100) *p++ = '0' + v / 100;
        if (v >= 10) *p++ = '0' + v / 10 % 10;
        *p++ = '0' + v % 10;
        if (i < 3) *p++ = '.';
    }
    *p = 0;
    return buf;
}
char *aye_fs_strchr(const char *, int) __asm__("strchr");
char *aye_fs_strchr(const char *s, int c) {
    for (;; s++) {
        if (*s == (char)c) return (char *)s;
        if (!*s) return 0;
    }
}
/* heap sort: any element size, no allocation */
static void aye_fs_swap(uint8_t *a, uint8_t *b, size_t n) {
    while (n--) {
        uint8_t t = *a;
        *a++ = *b;
        *b++ = t;
    }
}
static void aye_fs_sift(uint8_t *base, size_t i, size_t n, size_t size, int (*cmp)(const void *, const void *)) {
    for (;;) {
        size_t c = 2 * i + 1;
        if (c >= n) return;
        if (c + 1 < n && cmp(base + c * size, base + (c + 1) * size) < 0) c++;
        if (cmp(base + i * size, base + c * size) >= 0) return;
        aye_fs_swap(base + i * size, base + c * size, size);
        i = c;
    }
}
void aye_fs_qsort(void *, size_t, size_t, int (*)(const void *, const void *)) __asm__("qsort");
void aye_fs_qsort(void *base, size_t n, size_t size, int (*cmp)(const void *, const void *)) {
    uint8_t *b = base;
    if (n < 2 || !size) return;
    for (size_t i = n / 2; i--;) aye_fs_sift(b, i, n, size, cmp);
    for (size_t e = n - 1; e; e--) {
        aye_fs_swap(b, b + e * size, size);
        aye_fs_sift(b, 0, e, size, cmp);
    }
}
/* libm: what wasm has an instruction for is defined here; `sin`, `cos`,
   `tan`, `exp`, `log`, `log2`, `log10`, `pow`, `fmod`, `atan2`, `asin`,
   `acos`, `atan`, `hypot` and `strtod` stay `env` imports, which the
   loader fills from `Math` (see tests/wasm/loader.mjs). */
#define AYE_FS_MATH1(n, e) double aye_fs_##n(double x) __asm__(#n); double aye_fs_##n(double x) { return e; }
AYE_FS_MATH1(sqrt, __builtin_sqrt(x))
AYE_FS_MATH1(floor, __builtin_floor(x))
AYE_FS_MATH1(ceil, __builtin_ceil(x))
AYE_FS_MATH1(trunc, __builtin_trunc(x))
AYE_FS_MATH1(fabs, __builtin_fabs(x))
double aye_fs_copysign(double, double) __asm__("copysign");
double aye_fs_copysign(double x, double y) { return __builtin_copysign(x, y); }
/* halfway cases away from zero; wasm only has round-to-even */
double aye_fs_round(double) __asm__("round");
double aye_fs_round(double x) {
    double t = __builtin_trunc(x);
    if (__builtin_fabs(x - t) >= 0.5) t += __builtin_copysign(1.0, x);
    return __builtin_copysign(t, x);
}
/* `env.aye_clock(id)`: milliseconds as an f64, id 0 the time of day
   (`Date.now()`), 1 a clock that never goes back (`performance.now()`) */
__attribute__((import_module("env"), import_name("aye_clock"))) extern double aye_js_clock(int);
/* `env.aye_fmt_double(ptr, cap, x, n)`: writes `x.toExponential(n - 1)`
   (`d.ddde+X`) and a NUL to `ptr`, and returns its length */
__attribute__((import_module("env"), import_name("aye_fmt_double"))) extern int aye_js_fmt_double(char *, size_t, double, int);
/* std.time.sleep: a busy wait on the monotonic clock */
int aye_fs_nanosleep(const int64_t *, int64_t *) __asm__("nanosleep");
int aye_fs_nanosleep(const int64_t *req, int64_t *rem) {
    double end = aye_js_clock(1) + (double)req[0] * 1e3 + (double)req[1] / 1e6;
    while (aye_js_clock(1) < end) {}
    return 0;
}
/* std.sync on one thread: nothing contends for a mutex, nothing wakes a
   waiter (std.thread is not on this target) */
int aye_fs_pthread_mutex_init(void *m, const void *a) { return 0; }
int aye_fs_pthread_mutex_lock(void *m) { return 0; }
int aye_fs_pthread_mutex_unlock(void *m) { return 0; }
int aye_fs_pthread_mutex_destroy(void *m) { return 0; }
int aye_fs_pthread_cond_init(void *c, const void *a) { return 0; }
int aye_fs_pthread_cond_signal(void *c) { return 0; }
int aye_fs_pthread_cond_broadcast(void *c) { return 0; }
int aye_fs_pthread_cond_destroy(void *c) { return 0; }
int aye_fs_pthread_cond_wait(void *c, void *m) {
    static const char msg[] = "panic: waiting on a condition variable that no other thread can signal\n";
    aye_js_write(2, msg, sizeof msg - 1);
    aye_js_abort();
}
#else
#define AYE_SYM(n) AYE_STR(__USER_LABEL_PREFIX__) n
#define AYE_EXPORT(n)
#endif
extern int aye_rt_printf(const char *, ...) __asm__(AYE_SYM("printf"));
extern int aye_rt_dprintf(int, const char *, ...) __asm__(AYE_SYM("dprintf"));
extern long aye_rt_write(int, const void *, size_t) __asm__(AYE_SYM("write"));
extern int aye_rt_fflush(void *) __asm__(AYE_SYM("fflush"));
extern void aye_rt_abort(void) __asm__(AYE_SYM("abort")) __attribute__((noreturn));
extern void aye_rt_exit(int) __asm__(AYE_SYM("exit")) __attribute__((noreturn));
extern void *aye_rt_malloc(size_t) __asm__(AYE_SYM("malloc"));
extern void aye_rt_free(void *) __asm__(AYE_SYM("free"));
extern void *aye_rt_calloc(size_t, size_t) __asm__(AYE_SYM("calloc"));
extern int aye_rt_memcmp(const void *, const void *, size_t) __asm__(AYE_SYM("memcmp"));
extern int aye_rt_open(const char *, int, ...) __asm__(AYE_SYM("open"));
extern int aye_rt_access(const char *, int) __asm__(AYE_SYM("access"));
#ifdef __wasm32__
/* wasi-libc: `clockid_t` is a pointer to one of these constants */
extern const char _CLOCK_MONOTONIC, _CLOCK_REALTIME;
extern int aye_rt_clock_gettime(const void *, int64_t *) __asm__(AYE_SYM("clock_gettime"));
#else
extern int aye_rt_clock_gettime(int, int64_t *) __asm__(AYE_SYM("clock_gettime"));
#endif
#if defined(__APPLE__) && defined(__x86_64__)
extern int aye_rt_stat(const char *, void *) __asm__(AYE_SYM("stat$INODE64"));
#else
extern int aye_rt_stat(const char *, void *) __asm__(AYE_SYM("stat"));
#endif
#if defined(__APPLE__) && defined(__x86_64__)
#define AYE_INODE64 "$INODE64"
#else
#define AYE_INODE64 ""
#endif
extern int aye_rt_lstat(const char *, void *) __asm__(AYE_SYM("lstat" AYE_INODE64));
extern int aye_rt_mkdir(const char *, unsigned) __asm__(AYE_SYM("mkdir"));
extern int aye_rt_remove(const char *) __asm__(AYE_SYM("remove"));
extern int aye_rt_rename(const char *, const char *) __asm__(AYE_SYM("rename"));
extern uint8_t *aye_rt_opendir(const char *) __asm__(AYE_SYM("opendir" AYE_INODE64));
extern uint8_t *aye_rt_readdir(uint8_t *) __asm__(AYE_SYM("readdir" AYE_INODE64));
extern int aye_rt_closedir(uint8_t *) __asm__(AYE_SYM("closedir"));
extern void aye_rt_rewinddir(uint8_t *) __asm__(AYE_SYM("rewinddir"));
#define AYE_FILE(c) aye_files[(unsigned)(c) >> 16]
#define AYE_COL(c) ((c) & 0xffff)

/* Debug mode: where the program's own code, the code outside std, makes the
   call that is running (`line << 32 | col`; 0: nowhere). Each function
   outside std that calls sets it before a call and restores it when it
   returns, so while std runs it is the call that led there. A message adds
   it to a position in std: that is the line to look at. */
AYE_DATA _Thread_local __attribute__((unused)) uint64_t aye_from;
AYE_RT __attribute__((cold)) bool aye_has_from(int col, uint64_t from) {
    const char *f = AYE_FILE(col);
    return from && f[0] == 's' && f[1] == 't' && f[2] == 'd' && f[3] == '/';
}
AYE_RT __attribute__((cold)) void aye_print_from(int col, uint64_t from) {
    if (!aye_has_from(col, from)) return;
    aye_rt_dprintf(2, " (called from %s:%d:%d)", AYE_FILE((uint32_t)from), (int)(from >> 32), AYE_COL((uint32_t)from));
}
/* The end of a message about `line:col`, which the running call led to. */
AYE_RT __attribute__((cold)) void aye_print_end(int col) {
    aye_print_from(col, aye_from);
    aye_rt_dprintf(2, "\n");
}
AYE_RT __attribute__((noreturn, cold)) void aye_panic(int line, int col, const char *msg) {
    aye_rt_fflush(0);
    aye_rt_dprintf(2, "%s:%d:%d: panic: %s", AYE_FILE(col), line, AYE_COL(col), msg);
    aye_print_end(col);
    aye_rt_abort();
}
AYE_RT __attribute__((noreturn, cold)) void aye_panic_index(int line, int col, size_t i, size_t len) {
    aye_rt_fflush(0);
    aye_rt_dprintf(2, "%s:%d:%d: panic: index out of bounds: index %llu, len %llu", AYE_FILE(col), line, AYE_COL(col),
                   (unsigned long long)i, (unsigned long long)len);
    aye_print_end(col);
    aye_rt_abort();
}
AYE_RT __attribute__((noreturn, cold)) void aye_panic_slice(int line, int col, size_t lo, size_t hi, size_t len) {
    aye_rt_fflush(0);
    aye_rt_dprintf(2, "%s:%d:%d: panic: slice bounds out of range: [%llu..%llu] with len %llu", AYE_FILE(col), line, AYE_COL(col), (unsigned long long)lo, (unsigned long long)hi, (unsigned long long)len);
    aye_print_end(col);
    aye_rt_abort();
}
#define AYE_UNLIKELY(c) __builtin_expect(!!(c), 0)
/* Safe mode: a failed check does not call the runtime where it fails but
   stores the position and values in the function's `aye_p*_` locals and
   jumps to the one call of its kind at the end of the function
   (`AYE_PANIC_AT` and the others), so that a check costs clang's inliner
   a compare and a branch, not a call with its arguments. */
#define AYE_PANIC_VARS                                                                             \
    __attribute__((unused)) int aye_pl_, aye_pc_;                                                  \
    __attribute__((unused)) size_t aye_pa_, aye_pb_, aye_pn_;                                      \
    __attribute__((unused)) const char *aye_pm_;
#define AYE_PANIC_GO(l, c, m)                                                                      \
    { aye_pl_ = (int)(l); aye_pc_ = (c); aye_pm_ = (m); goto aye_panic_; }
#define AYE_PANIC_INDEX_GO(l, c, i, n)                                                             \
    { aye_pl_ = (int)(l); aye_pc_ = (c); aye_pa_ = (i); aye_pb_ = (n); goto aye_panic_index_; }
#define AYE_PANIC_SLICE_GO(l, c, lo, hi, n)                                                        \
    {                                                                                              \
        aye_pl_ = (int)(l); aye_pc_ = (c); aye_pa_ = (lo); aye_pb_ = (hi); aye_pn_ = (n);          \
        goto aye_panic_slice_;                                                                     \
    }
#define AYE_PANIC_AT aye_panic_: aye_panic(aye_pl_, aye_pc_, aye_pm_);
#define AYE_PANIC_INDEX_AT aye_panic_index_: aye_panic_index(aye_pl_, aye_pc_, aye_pa_, aye_pb_);
#define AYE_PANIC_SLICE_AT                                                                         \
    aye_panic_slice_: aye_panic_slice(aye_pl_, aye_pc_, aye_pa_, aye_pb_, aye_pn_);

/* `@hash`: each scalar is mixed in with SplitMix64's finalizer. A float
   hashes its bits, with -0.0 as 0.0 (they are `==`). */
AYE_RT uint64_t aye_hash_mix(uint64_t h, uint64_t v) {
    uint64_t x = h ^ (v + 0x9e3779b97f4a7c15ULL + (h << 6) + (h >> 2));
    x = (x ^ (x >> 30)) * 0xbf58476d1ce4e5b9ULL;
    x = (x ^ (x >> 27)) * 0x94d049bb133111ebULL;
    return x ^ (x >> 31);
}
AYE_RT uint64_t aye_hash_f64(double d) {
    uint64_t b;
    if (d == 0) d = 0;
    __builtin_memcpy(&b, &d, sizeof b);
    return b;
}

#define AYE_TRACE_MAX 64
/* Each thread has its own error return trace, and so does each coroutine
   (`aye_trace_buf` is the running coroutine's; null for the thread's). */
typedef struct aye_trace_ent { int line, col; } aye_trace_ent;
AYE_DATA _Thread_local __attribute__((unused)) aye_trace_ent aye_trace[AYE_TRACE_MAX];
AYE_DATA _Thread_local __attribute__((unused)) aye_trace_ent *aye_trace_buf;
AYE_DATA _Thread_local __attribute__((unused)) uint32_t aye_trace_len;
AYE_RT void aye_trace_push(int line, int col) {
    if (aye_trace_len < AYE_TRACE_MAX) {
        aye_trace_ent *t = aye_trace_buf ? aye_trace_buf : aye_trace;
        t[aye_trace_len].line = line;
        t[aye_trace_len].col = col;
    }
    aye_trace_len++;
}
/* `main` returned the error `e`: report it (with the trace in debug mode). */
AYE_RT int aye_main_error(uint16_t e) {
    aye_rt_fflush(0);
    aye_rt_dprintf(2, "error: %s\n", aye_error_names[e]);
    if (AYE_TRACE) {
        aye_rt_dprintf(2, "error return trace:\n");
        for (uint32_t i = 0; i < aye_trace_len && i < AYE_TRACE_MAX; i++) {
            aye_rt_dprintf(2, "%s:%d:%d\n", AYE_FILE(aye_trace[i].col), aye_trace[i].line, AYE_COL(aye_trace[i].col));
        }
        if (aye_trace_len > AYE_TRACE_MAX) aye_rt_dprintf(2, "(%u more)\n", aye_trace_len - AYE_TRACE_MAX);
    }
    return 1;
}

/* Allocator: a data pointer and a vtable of byte-level functions. `line` and
   `col` are the Aye call that allocates or frees; leak and double-free
   reports name it. `free` gets the size that was allocated. Alignment is
   at most 16, which malloc guarantees. */
typedef struct aye_alloc_vt {
    void *(*alloc)(void *self, size_t size, size_t align, int line, int col);
    void (*free)(void *self, void *p, size_t size, int line, int col);
} aye_alloc_vt;
typedef struct aye_Allocator { void *ptr; const aye_alloc_vt *vt; } aye_Allocator;
/* Debug mode: a use of freed memory panics where it happens. Freed memory is
   filled with AYE_POISON, so before a read or write through a pointer or a
   slice the generated code looks at the first byte there (`AYE_FRESH`), and
   only when that is AYE_POISON does `aye_stale` look the address up. Memory
   that goes to C or to the runtime is looked up at once, unless its length
   `n` is 0 (`AYE_FRESH_N`). AddressSanitizer does this by itself. */
#if AYE_TRACE && !defined(AYE_ASAN)
#define AYE_STALE 1
AYE_RT __attribute__((noinline)) void aye_stale(const void *p, int line, int col);
#define AYE_FRESH(lv, line, col) \
    if (sizeof(lv) && *(const uint8_t *)&(lv) == AYE_POISON) aye_stale((const void *)&(lv), line, col);
#define AYE_FRESH_N(p, n, line, col) if (n) aye_stale((const void *)(p), line, col);
#else
#define AYE_FRESH(lv, line, col)
#define AYE_FRESH_N(p, n, line, col)
#endif
AYE_RT void *aye_alloc(aye_Allocator a, size_t size, size_t align, int line, int col) {
    AYE_FRESH_N(a.ptr, 1, line, col)
    return a.vt->alloc(a.ptr, size, align, line, col);
}
AYE_RT void aye_free(aye_Allocator a, void *p, size_t size, int line, int col) {
    AYE_FRESH_N(a.ptr, 1, line, col)
    a.vt->free(a.ptr, p, size, line, col);
}
/* `n` elements of `size` bytes; null when the size overflows. */
AYE_RT void *aye_alloc_n(aye_Allocator a, size_t n, size_t size, size_t align, int line, int col) {
    if (size && n > SIZE_MAX / size) return 0;
    return aye_alloc(a, n * size, align, line, col);
}
/* Free a slice of `n` elements of `size` bytes; an empty one was not
   allocated. */
AYE_RT void aye_free_n(aye_Allocator a, void *p, size_t n, size_t size, int line, int col) {
    if (n) aye_free(a, p, n * size, line, col);
}

/* General: libc malloc/free. With `track` (AYE_TRACK: debug mode or
   `--leak-check`; and always the test allocator) each block has a header before it: its allocator, size,
   state, and where it was allocated and freed. Live blocks are in a
   doubly linked list, oldest first, for the leak report. A freed block is
   filled with AYE_POISON and kept in a FIFO quarantine of at most
   AYE_QUARANTINE bytes before libc gets it back, so its address is not
   reused soon: a second free of it panics, and when it leaves the
   quarantine (or at `deinit`) a byte that is no longer AYE_POISON means it
   was written after it was freed. Under AddressSanitizer the body of a
   quarantined block is also poisoned (unpoisoned before that check), so
   a read or write through a stale pointer is reported where it happens.
   Allocation and free take constant time. */
#define AYE_LIVE 0x4f52454c49564521ull
#define AYE_FREED 0x4f52454652454544ull
#define AYE_POISON 0xdd
#define AYE_QUARANTINE ((size_t)32 << 20)
typedef struct __attribute__((aligned(16))) aye_alloc_hdr {
    union {
        struct aye_alloc_hdr *prev; /* the live list */
        uint64_t free_from;         /* of a freed block: `aye_from` then */
    };
    struct aye_alloc_hdr *next; /* the live list, or the quarantine */
    void *owner;
    size_t size;
    int line, col, free_line, free_col;
    uint64_t state; /* AYE_LIVE or AYE_FREED */
    uint64_t from;  /* `aye_from` when it was allocated */
} aye_alloc_hdr;
/* Where a block was allocated and freed, with the calls that led there. */
AYE_RT __attribute__((cold)) void aye_print_alloc(const aye_alloc_hdr *h) {
    aye_rt_dprintf(2, "memory allocated at %s:%d:%d", AYE_FILE(h->col), h->line, AYE_COL(h->col));
    aye_print_from(h->col, h->from);
}
AYE_RT __attribute__((cold)) void aye_print_free(const aye_alloc_hdr *h) {
    aye_rt_dprintf(2, " freed at %s:%d:%d", AYE_FILE(h->free_col), h->free_line, AYE_COL(h->free_col));
    aye_print_from(h->free_col, h->free_from);
}
#ifndef __wasm32__
extern int aye_rt_sched_yield(void) __asm__(AYE_SYM("sched_yield"));
#endif
typedef struct aye_General {
    aye_alloc_hdr *head, *tail;   /* live blocks, oldest first */
    aye_alloc_hdr *qhead, *qtail; /* freed blocks, oldest first */
    size_t qbytes;
    bool track;
#ifndef __wasm32__
    int lock;
#endif
} aye_General;
AYE_RT void aye_general_lock(aye_General *g) {
#ifndef __wasm32__
    while (__atomic_exchange_n(&g->lock, 1, __ATOMIC_ACQUIRE)) aye_rt_sched_yield();
#else
    (void)g;
#endif
}
AYE_RT void aye_general_unlock(aye_General *g) {
#ifndef __wasm32__
    __atomic_store_n(&g->lock, 0, __ATOMIC_RELEASE);
#else
    (void)g;
#endif
}
#ifdef AYE_STALE
/* The freed memory: a bit per 16 bytes of address, in tables for 1 MiB each
   that are made when something in them is freed. */
#define AYE_GRANULE(p) ((uintptr_t)(p) >> 4)
#ifdef __wasm32__
AYE_DATA void *aye_freed[1];
#else
AYE_DATA void *aye_freed[1 << 14];
#endif
/* The table that `*at` points to; with `make`, a new one of `n` zero bytes
   if there is none. */
AYE_RT void *aye_table(void **at, size_t n, bool make) {
    void *t = __atomic_load_n(at, __ATOMIC_ACQUIRE), *old = 0;
    if (t || !make || !(t = aye_rt_calloc(1, n))) return t;
    if (__atomic_compare_exchange_n(at, &old, t, 0, __ATOMIC_ACQ_REL, __ATOMIC_ACQUIRE)) return t;
    aye_rt_free(t);
    return old;
}
AYE_RT uint64_t *aye_freed_bits(uintptr_t g, bool make) {
    if (g >> 30 >= sizeof aye_freed / sizeof *aye_freed) return 0;
    void **t = aye_table(&aye_freed[g >> 30], sizeof(void *) << 14, make);
    return t ? aye_table(&t[(g >> 16) & 0x3fff], 1 << 13, make) : 0;
}
AYE_RT bool aye_is_freed(uintptr_t g) {
    uint64_t *w = aye_freed_bits(g, false);
    return w && __atomic_load_n(&w[(g & 0xffff) >> 6], __ATOMIC_RELAXED) >> (g & 63) & 1;
}
AYE_RT void aye_mark(uintptr_t g, uintptr_t end, bool freed) {
    while (g < end) {
        uintptr_t stop = (g | 0xffff) + 1;
        if (stop > end) stop = end;
        uint64_t *w = aye_freed_bits(g, freed);
        if (!w) g = stop;
        while (g < stop) {
            unsigned b = g & 63, n = 64 - b < stop - g ? 64 - b : (unsigned)(stop - g);
            uint64_t m = ~0ull >> (64 - n) << b, *at = &w[(g & 0xffff) >> 6];
            if (freed) __atomic_fetch_or(at, m, __ATOMIC_RELAXED);
            else __atomic_fetch_and(at, ~m, __ATOMIC_RELAXED);
            g += n;
        }
    }
}
/* The bytes `from..to` are freed, or live again. */
#define AYE_HIDE(from, to) aye_mark(AYE_GRANULE(from), AYE_GRANULE(to), true)
#define AYE_SHOW(from, to) aye_mark(AYE_GRANULE(from), AYE_GRANULE(to), false)
/* Panic if `p` is in freed memory. */
AYE_RT void aye_stale(const void *p, int line, int col) {
    uintptr_t g = AYE_GRANULE(p);
    if (!aye_is_freed(g)) return;
    /* A header is between two blocks: this block begins where the bits do. */
    while (aye_is_freed(g - 1)) g--;
    const aye_alloc_hdr *h = (const aye_alloc_hdr *)(g << 4) - 1;
    aye_rt_fflush(0);
    aye_rt_dprintf(2, "%s:%d:%d: panic: use after free: ", AYE_FILE(col), line, AYE_COL(col));
    aye_print_alloc(h);
    aye_rt_dprintf(2, " and");
    aye_print_free(h);
    aye_rt_dprintf(2, " is used here");
    aye_print_end(col);
    aye_rt_abort();
}
#else
#define AYE_HIDE(from, to) ((void)0)
#define AYE_SHOW(from, to) ((void)0)
#endif
AYE_RT void *aye_general_alloc(void *self, size_t size, size_t align, int line, int col) {
    aye_General *g = self;
    (void)align;
    if (!g->track) return aye_rt_malloc(size ? size : 1);
    if (size > SIZE_MAX - sizeof(aye_alloc_hdr)) return 0;
    aye_alloc_hdr *h = aye_rt_malloc(sizeof *h + size);
    if (!h) return 0;
    aye_general_lock(g);
    *h = (aye_alloc_hdr){.prev = g->tail, .owner = g, .size = size, .line = line, .col = col, .state = AYE_LIVE, .from = aye_from};
    if (g->tail) g->tail->next = h; else g->head = h;
    g->tail = h;
    aye_general_unlock(g);
    return h + 1;
}
/* Check that nothing wrote to a quarantined block since it was freed. */
AYE_RT void aye_general_verify(const aye_alloc_hdr *h) {
    const unsigned char *b = (const unsigned char *)(h + 1);
    size_t i = 0;
    AYE_ASAN_UNPOISON(b, h->size);
    for (; i + 8 <= h->size; i += 8) {
        uint64_t w;
        __builtin_memcpy(&w, b + i, 8);
        if (w != 0xddddddddddddddddull) break;
    }
    for (; i < h->size; i++) {
        if (b[i] != AYE_POISON) {
            aye_rt_fflush(0);
            aye_rt_dprintf(2, "%s:%d:%d: panic: use after free: ", AYE_FILE(h->free_col), h->free_line, AYE_COL(h->free_col));
            aye_print_alloc(h);
            aye_rt_dprintf(2, " and freed here");
            aye_print_from(h->free_col, h->free_from);
            aye_rt_dprintf(2, " was written after it was freed\n");
            aye_rt_abort();
        }
    }
}
/* Give quarantined blocks back to libc. */
AYE_RT void aye_general_release(aye_alloc_hdr *h) {
    for (aye_alloc_hdr *next; h; h = next) {
        next = h->next;
        aye_general_verify(h);
        h->state = 0;
        AYE_SHOW(h + 1, (char *)(h + 1) + h->size + 15);
        aye_rt_free(h);
    }
}
/* Add the freed block `h` to the quarantine of `g`, which is locked. Returns
   the blocks that no longer fit, for `aye_general_release`. */
AYE_RT aye_alloc_hdr *aye_quarantine(aye_General *g, aye_alloc_hdr *h) {
    aye_alloc_hdr *evict = 0;
    h->next = 0;
    if (g->qtail) g->qtail->next = h; else g->qhead = h;
    g->qtail = h;
    g->qbytes += sizeof *h + h->size;
    while (g->qbytes > AYE_QUARANTINE) {
        aye_alloc_hdr *old = g->qhead;
        g->qhead = old->next;
        if (!g->qhead) g->qtail = 0;
        g->qbytes -= sizeof *old + old->size;
        old->next = evict;
        evict = old;
    }
    return evict;
}
#ifdef AYE_STALE
/* The quarantine of the Generals that are gone: a use of their memory is
   still found. */
AYE_DATA aye_General aye_gone;
#endif
AYE_RT void aye_general_free(void *self, void *p, size_t size, int line, int col) {
    aye_General *g = self;
    (void)size;
    if (!g->track) {
        aye_rt_free(p);
        return;
    }
    if ((uintptr_t)p % 16) {
        aye_panic(line, col, "free of memory that this allocator did not allocate");
    }
    aye_alloc_hdr *h = (aye_alloc_hdr *)p - 1;
    aye_alloc_hdr *evict;
    aye_general_lock(g);
    if (h->owner != g || (h->state != AYE_LIVE && h->state != AYE_FREED)) {
        aye_panic(line, col, "free of memory that this allocator did not allocate");
    }
    if (h->state == AYE_FREED) {
        aye_rt_fflush(0);
        aye_rt_dprintf(2, "%s:%d:%d: panic: double free of ", AYE_FILE(col), line, AYE_COL(col));
        aye_print_alloc(h);
        aye_rt_dprintf(2, " and already");
        aye_print_free(h);
        if (aye_has_from(col, aye_from)) aye_rt_dprintf(2, ", freed again here");
        aye_print_end(col);
        aye_rt_abort();
    }
    if (h->prev) h->prev->next = h->next; else g->head = h->next;
    if (h->next) h->next->prev = h->prev; else g->tail = h->prev;
    h->state = AYE_FREED;
    h->free_line = line;
    h->free_col = col;
    __builtin_memset(h + 1, AYE_POISON, h->size);
    AYE_HIDE(h + 1, (char *)(h + 1) + h->size + 15);
    AYE_ASAN_POISON(h + 1, h->size);
    h->free_from = aye_from;
    evict = aye_quarantine(g, h);
    aye_general_unlock(g);
    aye_general_release(evict);
}
AYE_DATA __attribute__((unused)) const aye_alloc_vt aye_general_vt AYE_INIT({aye_general_alloc, aye_general_free});
AYE_RT aye_General aye_general_init(void) { return (aye_General){.track = AYE_TRACK}; }
AYE_RT aye_Allocator aye_general_allocator(aye_General *g) { return (aye_Allocator){g, &aye_general_vt}; }
/* Report each allocation that was not freed, in allocation order, then
   free all memory (checking the quarantined blocks). Returns the number of
   leaks. */
AYE_RT size_t aye_general_deinit(aye_General *g) {
    aye_general_lock(g);
    aye_alloc_hdr *live = g->head;
    aye_alloc_hdr *quar = g->qhead;
    g->head = g->tail = 0;
    g->qhead = g->qtail = 0;
    g->qbytes = 0;
    aye_general_unlock(g);
    size_t leaks = 0;
    for (aye_alloc_hdr *h = live, *next; h; h = next) {
        next = h->next;
        if (!leaks) aye_rt_fflush(0);
        aye_rt_dprintf(2, "%s:%d:%d: leak: %llu bytes allocated here were never freed", AYE_FILE(h->col), h->line, AYE_COL(h->col), (unsigned long long)h->size);
        aye_print_from(h->col, h->from);
        aye_rt_dprintf(2, "\n");
        leaks++;
        h->state = 0;
        aye_rt_free(h);
    }
#ifdef AYE_STALE
    for (aye_alloc_hdr *h = quar, *next; h; h = next) {
        next = h->next;
        aye_general_verify(h);
        aye_general_lock(&aye_gone);
        aye_alloc_hdr *evict = aye_quarantine(&aye_gone, h);
        aye_general_unlock(&aye_gone);
        aye_general_release(evict);
    }
#else
    aye_general_release(quar);
#endif
    return leaks;
}

/* Arena: bump allocation in chunks from the backing allocator. `free` does
   nothing; `deinit` frees every chunk; `reset` frees every chunk but the
   first (the oldest, last in the list) and rewinds it. In debug mode it
   frees that one too: given out again, its memory would hide each use of a
   stale pointer from before. Under AddressSanitizer `reset` poisons the
   kept chunk and each allocation unpoisons its bytes, so such a use is
   reported until the memory is given out again. */
typedef struct aye_arena_chunk { struct aye_arena_chunk *next; size_t size; } aye_arena_chunk;
typedef struct aye_Arena { aye_Allocator backing; aye_arena_chunk *chunks; size_t used; } aye_Arena;
#define AYE_ARENA_CHUNK 4096
AYE_RT void *aye_arena_alloc(void *self, size_t size, size_t align, int line, int col) {
    aye_Arena *a = self;
    aye_arena_chunk *c = a->chunks;
    if (c) {
        size_t off = (a->used + align - 1) & ~(align - 1);
        if (off <= c->size && size <= c->size - off) {
            a->used = off + size;
            AYE_ASAN_UNPOISON((char *)(c + 1) + off, size);
            return (char *)(c + 1) + off;
        }
    }
    size_t cap = size > AYE_ARENA_CHUNK ? size : AYE_ARENA_CHUNK;
    c = aye_alloc(a->backing, sizeof(aye_arena_chunk) + cap, 16, line, col);
    if (!c) return 0;
    c->next = a->chunks;
    c->size = cap;
    a->chunks = c;
    a->used = size;
    return c + 1;
}
AYE_RT void aye_arena_free(void *self, void *p, size_t size, int line, int col) {}
AYE_DATA __attribute__((unused)) const aye_alloc_vt aye_arena_vt AYE_INIT({aye_arena_alloc, aye_arena_free});
AYE_RT aye_Arena aye_arena_init(aye_Allocator backing) { return (aye_Arena){backing, 0, 0}; }
AYE_RT aye_Allocator aye_arena_allocator(aye_Arena *a) { return (aye_Allocator){a, &aye_arena_vt}; }
AYE_RT void aye_arena_deinit(aye_Arena *a, int line, int col) {
    for (aye_arena_chunk *c = a->chunks, *next; c; c = next) {
        next = c->next;
        AYE_ASAN_UNPOISON(c + 1, c->size);
        aye_free(a->backing, c, sizeof(aye_arena_chunk) + c->size, line, col);
    }
    a->chunks = 0;
    a->used = 0;
}
AYE_RT void aye_arena_reset(aye_Arena *a, int line, int col) {
#ifdef AYE_STALE
    aye_arena_deinit(a, line, col);
#else
    aye_arena_chunk *c = a->chunks;
    if (!c) return;
    while (c->next) {
        aye_arena_chunk *next = c->next;
        aye_free(a->backing, c, sizeof(aye_arena_chunk) + c->size, line, col);
        c = next;
    }
    AYE_ASAN_POISON(c + 1, c->size);
    a->chunks = c;
    a->used = 0;
#endif
}

/* A `[]u8` is written by its length: `%.*s` stops at a NUL byte and takes
   an `int`. Out of line, so that a use costs clang one call, as `printf`
   did. This one goes to stderr, for `std.log` and assertions; macOS's
   `write` rejects more than INT_MAX bytes at once. */
AYE_RT __attribute__((noinline)) void aye_log_s(const uint8_t *p, size_t n) {
    const size_t max = (size_t)1 << 30;
    while (n) {
        long w = aye_rt_write(2, p, n < max ? n : max);
        if (w <= 0) return;
        p += w;
        n -= (size_t)w;
    }
}

/* Tests: the leak-checked allocator, assertions, and the end of a test. A
   failed assertion ends the test process with status 1. */
AYE_DATA __attribute__((unused)) aye_General aye_test_gpa AYE_INIT({.track = true});
AYE_RT aye_Allocator aye_test_allocator(void) { return aye_general_allocator(&aye_test_gpa); }
#define AYE_ASSERT_FAILED(line, col, fmt, ...)                                                                  \
    do {                                                                                                         \
        aye_rt_fflush(0);                                                                                        \
        aye_rt_dprintf(2, "%s:%d:%d: assertion failed: " fmt, AYE_FILE(col), line, AYE_COL(col), __VA_ARGS__);   \
        aye_print_end(col);                                                                                      \
        aye_rt_exit(1);                                                                                          \
    } while (0)
AYE_RT void aye_expect(bool c, int line, int col) {
    if (!c) AYE_ASSERT_FAILED(line, col, "%s", "condition is false");
}
AYE_RT void aye_expect_eq_i(int64_t want, int64_t got, int line, int col) {
    if (want != got) AYE_ASSERT_FAILED(line, col, "expected %lld, found %lld", (long long)want, (long long)got);
}
AYE_RT void aye_expect_eq_u(uint64_t want, uint64_t got, int line, int col) {
    if (want != got)
        AYE_ASSERT_FAILED(line, col, "expected %llu, found %llu", (unsigned long long)want, (unsigned long long)got);
}
AYE_RT void aye_expect_eq_f(double want, double got, int line, int col) {
    if (want != got) AYE_ASSERT_FAILED(line, col, "expected %g, found %g", want, got);
}
AYE_RT void aye_expect_eq_b(bool want, bool got, int line, int col) {
    if (want != got) AYE_ASSERT_FAILED(line, col, "expected %s, found %s", want ? "true" : "false", got ? "true" : "false");
}
AYE_RT void aye_expect_eq_s(const uint8_t *wp, size_t wn, const uint8_t *gp, size_t gn, int line, int col) {
    if (wn == gn && aye_rt_memcmp(wp, gp, wn) == 0) return;
    aye_rt_fflush(0);
    aye_rt_dprintf(2, "%s:%d:%d: assertion failed: expected \"", AYE_FILE(col), line, AYE_COL(col));
    aye_log_s(wp, wn);
    aye_rt_dprintf(2, "\", found \"");
    aye_log_s(gp, gn);
    aye_rt_dprintf(2, "\"\n");
    aye_rt_exit(1);
}
/* A test returned `err` (0: no error): report it (with the trace in debug
   mode) and the leaks of the test allocator. Returns the exit status. */
AYE_RT int aye_test_end(uint16_t err) {
    int status = err ? aye_main_error(err) : 0;
    if (aye_general_deinit(&aye_test_gpa)) status = 1;
    return status;
}

AYE_RT void aye_print_i(int64_t v, bool nl) { aye_rt_printf(nl ? "%lld\n" : "%lld", (long long)v); }
AYE_RT void aye_print_u(uint64_t v, bool nl) { aye_rt_printf(nl ? "%llu\n" : "%llu", (unsigned long long)v); }
AYE_RT void aye_print_f(double v, bool nl) { aye_rt_printf(nl ? "%g\n" : "%g", v); }
AYE_RT void aye_print_b(bool v, bool nl) { aye_rt_printf(nl ? "%s\n" : "%s", v ? "true" : "false"); }
#ifdef AYE_FREESTANDING
/* one `env.aye_write` when it all fits the buffer, as for `printf` */
AYE_RT __attribute__((noinline)) void aye_print_s(const uint8_t *p, size_t n, bool nl) {
    aye_fs_out o = {1, 0};
    aye_fs_put(&o, (const char *)p, n);
    if (nl) aye_fs_put(&o, "\n", 1);
    aye_fs_flush(&o);
}
#else
#ifdef __APPLE__
extern void *aye_rt_stdout __asm__(AYE_SYM("__stdoutp"));
#else
extern void *aye_rt_stdout __asm__(AYE_SYM("stdout"));
#endif
extern size_t aye_rt_fwrite(const void *, size_t, size_t, void *) __asm__(AYE_SYM("fwrite"));
extern int aye_rt_putc_unlocked(int, void *) __asm__(AYE_SYM("putc_unlocked"));
#ifdef __wasm32__ /* one thread, and not every wasi-libc has the lock */
#define aye_rt_flockfile(f) ((void)0)
#define aye_rt_funlockfile(f) ((void)0)
#else
extern void aye_rt_flockfile(void *) __asm__(AYE_SYM("flockfile"));
extern void aye_rt_funlockfile(void *) __asm__(AYE_SYM("funlockfile"));
#endif
/* Into the buffer that `printf` fills, so the output stays in order; the
   lock keeps a line whole when several threads print, as `printf` does. */
AYE_RT __attribute__((noinline)) void aye_print_s(const uint8_t *p, size_t n, bool nl) {
    aye_rt_flockfile(aye_rt_stdout);
    aye_rt_fwrite(p, 1, n, aye_rt_stdout);
    if (nl) aye_rt_putc_unlocked('\n', aye_rt_stdout);
    aye_rt_funlockfile(aye_rt_stdout);
}
#endif

/* std.log: each piece of the format and argument is written to stderr. */
AYE_RT void aye_log_i(int64_t v) { aye_rt_dprintf(2, "%lld", (long long)v); }
AYE_RT void aye_log_u(uint64_t v) { aye_rt_dprintf(2, "%llu", (unsigned long long)v); }
AYE_RT void aye_log_f(double v) { aye_rt_dprintf(2, "%g", v); }
AYE_RT void aye_log_b(bool v) { aye_rt_dprintf(2, "%s", v ? "true" : "false"); }
AYE_RT void aye_log_e(uint16_t e) { aye_rt_dprintf(2, "%s", aye_error_names[e]); }

/* Hooks that std calls through `extern fn`: the program's arguments;
   `open` for reading or `create` (write, create, truncate) with a path that
   is not NUL-terminated (the fd, or -errno); `exists`; and the monotonic
   clock in nanoseconds. Flag and clock values and errno numbers differ
   between macOS, Linux and wasi-libc (wasm32-wasip1). */
AYE_DATA int aye_argc;
AYE_DATA char **aye_argv;
AYE_RT int32_t aye_std_argc(void) { return aye_argc; }
/* Debug mode? std frees memory then that it would reuse otherwise. */
AYE_RT bool aye_std_debug(void) { return AYE_TRACE; }
AYE_RT uint8_t *aye_std_argv(int32_t i) { return (uint8_t *)aye_argv[i]; }
#ifdef __wasm32__
/* WASI has no processes and wasi-libc no `getpid`; programs use it for
   unique file names. */
__attribute__((weak)) int getpid(void) { return 1; }
#endif
#ifdef __APPLE__
extern int *aye_rt_errno_loc(void) __asm__(AYE_SYM("__error"));
#else
extern int *aye_rt_errno_loc(void) __asm__(AYE_SYM("__errno_location"));
#endif
#ifdef __APPLE__
#define AYE_O_RDONLY 0x01000000 /* O_CLOEXEC */
#define AYE_O_CREATE 0x01000601 /* O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC */
#define AYE_CLOCK_MONOTONIC 6
#define AYE_ENOTEMPTY 66
#define AYE_D_TYPE 20 /* dirent: d_type, then d_name */
#define AYE_NSEC(v) (v)
#elif defined(__wasm32__)
#define AYE_O_RDONLY 0x04000000
#define AYE_O_CREATE 0x10009000 /* O_WRONLY | O_CREAT | O_TRUNC */
#define AYE_CLOCK_MONOTONIC (&_CLOCK_MONOTONIC)
#define AYE_ENOTEMPTY 55
#define AYE_D_TYPE 8 /* dirent: d_ino, d_type, then d_name */
#define AYE_NSEC(v) ((int64_t)(uint32_t)(v)) /* tv_nsec is a 32-bit long; the padding is not zeroed */
#else
#define AYE_O_RDONLY 02000000 /* O_CLOEXEC */
#define AYE_O_CREATE 02001101 /* O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC */
#define AYE_CLOCK_MONOTONIC 1
#define AYE_ENOTEMPTY 39
#define AYE_D_TYPE 18
#define AYE_NSEC(v) (v)
#endif
/* `errno` in the Linux numbers that std compares (ENOENT 2, EACCES 13,
   EEXIST 17, ENOTEMPTY 39, ...). macOS keeps the rest as they are; wasi's
   numbers are all different. */
static __attribute__((unused)) int aye_errno(void) {
    int e = *aye_rt_errno_loc();
#ifdef __wasm32__
    switch (e) {
    case 63: return 1;   /* EPERM */
    case 44: return 2;   /* ENOENT */
    case 71: return 3;   /* ESRCH */
    case 27: return 4;   /* EINTR */
    case 29: return 5;   /* EIO */
    case 60: return 6;   /* ENXIO */
    case 1: return 7;    /* E2BIG */
    case 8: return 9;    /* EBADF */
    case 6: return 11;   /* EAGAIN */
    case 48: return 12;  /* ENOMEM */
    case 2: return 13;   /* EACCES */
    case 21: return 14;  /* EFAULT */
    case 10: return 16;  /* EBUSY */
    case 20: return 17;  /* EEXIST */
    case 75: return 18;  /* EXDEV */
    case 43: return 19;  /* ENODEV */
    case 54: return 20;  /* ENOTDIR */
    case 31: return 21;  /* EISDIR */
    case 28: return 22;  /* EINVAL */
    case 41: return 23;  /* ENFILE */
    case 33: return 24;  /* EMFILE */
    case 59: return 25;  /* ENOTTY */
    case 74: return 26;  /* ETXTBSY */
    case 22: return 27;  /* EFBIG */
    case 51: return 28;  /* ENOSPC */
    case 70: return 29;  /* ESPIPE */
    case 69: return 30;  /* EROFS */
    case 34: return 31;  /* EMLINK */
    case 64: return 32;  /* EPIPE */
    case 37: return 36;  /* ENAMETOOLONG */
    case 52: return 38;  /* ENOSYS */
    case 55: return 39;  /* ENOTEMPTY */
    case 32: return 40;  /* ELOOP */
    }
#endif
    return e;
}
static __attribute__((unused)) char *aye_c_path(uint8_t *path, size_t len) {
    char *p = aye_rt_malloc(len + 1);
    if (!p) return 0;
    for (size_t i = 0; i < len; i++) p[i] = (char)path[i];
    p[len] = 0;
    return p;
}
static __attribute__((unused)) int32_t aye_std_open_flags(uint8_t *path, size_t len, int flags) {
    char *p = aye_c_path(path, len);
    if (!p) return -12;
    int fd = aye_rt_open(p, flags, 0644);
    int err = fd < 0 ? aye_errno() : 0;
    aye_rt_free(p);
    return fd < 0 ? -err : fd;
}
AYE_RT int32_t aye_std_open(uint8_t *path, size_t len) { return aye_std_open_flags(path, len, AYE_O_RDONLY); }
AYE_RT int32_t aye_std_create(uint8_t *path, size_t len) { return aye_std_open_flags(path, len, AYE_O_CREATE); }
AYE_RT bool aye_std_exists(uint8_t *path, size_t len) {
    char *p = aye_c_path(path, len);
    if (!p) return false;
    int r = aye_rt_access(p, 0);
    aye_rt_free(p);
    return r == 0;
}
/* std.fs: stat, readDir, mkdir, remove and rename. `-errno` as a result
   keeps the numbers that are the same on both OSes; ENOTEMPTY (66 on macOS,
   39 on Linux) is -39 on both. */
static __attribute__((unused)) int32_t aye_std_fail(void) {
    int e = aye_errno();
    return e == AYE_ENOTEMPTY ? -39 : -e;
}
/* `lstat` (`stat` if `follow`) of the NUL-terminated `path` into `st`
   (std.fs reads the fields per OS); 0, or -errno. Only the symbol is
   chosen here: `stat$INODE64` on x86_64 macOS. */
AYE_RT int32_t aye_std_statbuf(uint8_t *path, bool follow, int64_t *st) {
    int r = follow ? aye_rt_stat((char *)path, st) : aye_rt_lstat((char *)path, st);
    return r != 0 ? aye_std_fail() : 0;
}
/* `mkdir` (op 0), `remove` (op 1) of `path`, and `rename` (op 2) of `path`
   to `to`; 0, or -errno. */
AYE_RT int32_t aye_std_pathop(int32_t op, uint8_t *path, size_t len, uint8_t *to, size_t tolen) {
    char *p = aye_c_path(path, len);
    char *q = op == 2 ? aye_c_path(to, tolen) : 0;
    int32_t err = -12;
    if (p && (op != 2 || q)) {
        int r = op == 0 ? aye_rt_mkdir(p, 0777) : op == 1 ? aye_rt_remove(p) : aye_rt_rename(p, q);
        err = r != 0 ? aye_std_fail() : 0;
    }
    aye_rt_free(p);
    aye_rt_free(q);
    return err;
}
/* `opendir`: the directory, or null with -errno in `*err`. */
AYE_RT uint8_t *aye_std_opendir(uint8_t *path, size_t len, int32_t *err) {
    char *p = aye_c_path(path, len);
    if (!p) {
        *err = -12;
        return 0;
    }
    uint8_t *d = aye_rt_opendir(p);
    if (!d) *err = aye_std_fail();
    aye_rt_free(p);
    return d;
}
/* `readdir`: the next entry's NUL-terminated name, and its `d_type` in
   `*kind`; null at the end. */
AYE_RT uint8_t *aye_std_readdir(uint8_t *dir, int32_t *kind) {
    uint8_t *e = aye_rt_readdir(dir);
    if (!e) return 0;
    *kind = e[AYE_D_TYPE];
#ifdef __wasm32__ /* WASI file types to the DT_* values of Linux */
    static const uint8_t dt[8] = {0, 6, 2, 4, 8, 12, 12, 10};
    *kind = *kind < 8 ? dt[*kind] : 0;
#endif
    return e + AYE_D_TYPE + 1;
}
/* `closedir` and `rewinddir` under our own names: a program that
   `@cimport`s dirent.h declares the libc names itself (E0096). */
AYE_RT void aye_std_closedir(uint8_t *dir) { aye_rt_closedir(dir); }
AYE_RT void aye_std_rewinddir(uint8_t *dir) { aye_rt_rewinddir(dir); }
/* std.os.getenv: the value (not a copy), or null. `name` is not
   NUL-terminated. */
extern char *aye_rt_getenv(const char *) __asm__(AYE_SYM("getenv"));
AYE_RT uint8_t *aye_std_getenv(uint8_t *name, size_t len) {
    char *p = aye_c_path(name, len);
    if (!p) return 0;
    char *v = aye_rt_getenv(p);
    aye_rt_free(p);
    return (uint8_t *)v;
}
/* std.process.spawn: `args` holds `argc` NUL-terminated strings one after
   another; `modes` has two bits per stream, stdin lowest (0: inherit, 1: a
   pipe). `out` gets the process id, then the parent's end of the stdin,
   stdout and stderr pipes (-1 where there is none). Returns 0 or the errno
   of the failure, including that of `execvp` in the child, which reports it
   through a close-on-exec pipe. Every pipe end is close-on-exec (made so
   atomically by `pipe2` on Linux, by `fcntl` after `pipe` on macOS); `dup2`
   clears the flag on the child's 0, 1 and 2. `args` goes on with `envc`
   NUL-terminated `NAME=value` strings (`envc` < 0: the child inherits this
   process's environment) and, when `hascwd` is set, one more string, the
   child's working directory. The first spawn sets SIGPIPE to ignored in
   this process, so that a write to an exited child's stdin fails with
   EPIPE; the child gets the default action back before `execvp`. */
extern int aye_rt_pipe(int *) __asm__(AYE_SYM("pipe"));
#ifdef __linux__
extern int aye_rt_pipe2(int *, int) __asm__(AYE_SYM("pipe2"));
#endif
extern int aye_rt_close(int) __asm__(AYE_SYM("close"));
extern int aye_rt_dup2(int, int) __asm__(AYE_SYM("dup2"));
extern int aye_rt_fork(void) __asm__(AYE_SYM("fork"));
extern int aye_rt_execvp(const char *, char *const *) __asm__(AYE_SYM("execvp"));
extern long aye_rt_read_fd(int, void *, size_t) __asm__(AYE_SYM("read"));
extern long aye_rt_write_fd(int, const void *, size_t) __asm__(AYE_SYM("write"));
extern int aye_rt_waitpid(int, int *, int) __asm__(AYE_SYM("waitpid"));
extern int aye_rt_fcntl(int, int, ...) __asm__(AYE_SYM("fcntl"));
extern int aye_rt_chdir(const char *) __asm__(AYE_SYM("chdir"));
extern void (*aye_rt_signal(int, void (*)(int)))(int) __asm__(AYE_SYM("signal"));
extern char **aye_rt_environ __asm__(AYE_SYM("environ"));
extern void aye_rt_exit_now(int) __asm__(AYE_SYM("_exit")) __attribute__((noreturn));
static __attribute__((unused)) int aye_cloexec_pipe(int *p) {
#ifdef __linux__
    return aye_rt_pipe2(p, 02000000);
#else
    if (aye_rt_pipe(p) != 0) return -1;
    aye_rt_fcntl(p[0], 2, 1);
    aye_rt_fcntl(p[1], 2, 1);
    return 0;
#endif
}
AYE_RT int32_t aye_std_spawn(uint8_t *args, int32_t argc, int32_t envc, int32_t hascwd, int32_t modes, int32_t *out) {
    int pp[3][2] = {{-1, -1}, {-1, -1}, {-1, -1}};
    int ep[2] = {-1, -1};
    int err = 0;
    int pid = -1;
    int ne = envc < 0 ? 0 : envc;
    char **argv = aye_rt_malloc(((size_t)argc + 1 + (size_t)ne + 1) * sizeof(char *));
    if (!argv) return 12;
    char **envp = argv + argc + 1;
    char *a = (char *)args;
    for (int i = 0; i < argc; i++) {
        argv[i] = a;
        while (*a) a++;
        a++;
    }
    argv[argc] = 0;
    for (int i = 0; i < ne; i++) {
        envp[i] = a;
        while (*a) a++;
        a++;
    }
    envp[ne] = 0;
    char *cwd = hascwd ? a : 0;
    aye_rt_signal(13, (void (*)(int))1);
    for (int s = 0; s < 3; s++) {
        if (((modes >> (2 * s)) & 3) == 0) continue;
        if (aye_cloexec_pipe(pp[s]) != 0) { err = *aye_rt_errno_loc(); goto fail; }
    }
    if (aye_cloexec_pipe(ep) != 0) { err = *aye_rt_errno_loc(); goto fail; }
    aye_rt_fflush(0);
    pid = aye_rt_fork();
    if (pid < 0) { err = *aye_rt_errno_loc(); goto fail; }
    if (pid == 0) {
        for (int s = 0; s < 3; s++) {
            if (pp[s][0] < 0) continue;
            if (aye_rt_dup2(s == 0 ? pp[s][0] : pp[s][1], s) < 0) goto child_fail;
        }
        aye_rt_signal(13, (void (*)(int))0);
        if (cwd && aye_rt_chdir(cwd) != 0) goto child_fail;
        if (envc >= 0) aye_rt_environ = envp;
        aye_rt_execvp(argv[0], argv);
    child_fail:;
        int e = *aye_rt_errno_loc();
        aye_rt_write_fd(ep[1], &e, sizeof e);
        aye_rt_exit_now(127);
    }
    aye_rt_close(ep[1]);
    ep[1] = -1;
    long n;
    do {
        n = aye_rt_read_fd(ep[0], &err, sizeof err);
    } while (n < 0 && *aye_rt_errno_loc() == 4);
    if (n == (long)sizeof err) {
        int st;
        while (aye_rt_waitpid(pid, &st, 0) < 0 && *aye_rt_errno_loc() == 4) {}
        goto fail;
    }
    err = 0;
    aye_rt_close(ep[0]);
    out[0] = pid;
    for (int s = 0; s < 3; s++) {
        out[s + 1] = -1;
        if (pp[s][0] < 0) continue;
        aye_rt_close(s == 0 ? pp[s][0] : pp[s][1]);
        out[s + 1] = s == 0 ? pp[s][1] : pp[s][0];
    }
    aye_rt_free(argv);
    return 0;
fail:
    for (int s = 0; s < 3; s++) {
        if (pp[s][0] >= 0) { aye_rt_close(pp[s][0]); aye_rt_close(pp[s][1]); }
    }
    if (ep[0] >= 0) aye_rt_close(ep[0]);
    if (ep[1] >= 0) aye_rt_close(ep[1]);
    aye_rt_free(argv);
    return err ? err : 5;
}
AYE_RT double aye_std_inf(void) { return __builtin_inf(); }
AYE_RT double aye_std_nan(void) { return __builtin_nan(""); }
/* std.text and std.json: the first `n` (1 to 17) decimal digits of `x` >= 0,
   correctly rounded, written into the caller's `out` buffer (reentrant and
   thread-safe, with no static buffer and no libc `ecvt`), with the decimal
   point's position in `*pt` and 0 in `*sg`. Uses `snprintf` on hosted and
   WASI targets (freestanding: JS's `toExponential`). */
#ifndef AYE_FREESTANDING
extern int aye_rt_snprintf(char *, size_t, const char *, ...) __asm__(AYE_SYM("snprintf"));
#endif
AYE_RT void aye_std_ecvt(double x, int32_t n, uint8_t *out, int32_t *pt, int32_t *sg) {
    char buf[48];
#ifdef AYE_FREESTANDING
    aye_js_fmt_double(buf, sizeof buf, x, n); /* d.ddde+X, from JS */
#else
    aye_rt_snprintf(buf, sizeof buf, "%.*e", n - 1, x); /* d.ddde+XX */
#endif
    int k = 0, i = 0;
    for (; buf[i] && buf[i] != 'e'; i++) {
        if (buf[i] >= '0' && buf[i] <= '9') out[k++] = (uint8_t)buf[i];
    }
    int e = 0, neg = buf[i] && buf[i + 1] == '-';
    if (buf[i]) {
        for (i += 2; buf[i]; i++) e = e * 10 + (buf[i] - '0');
    }
    out[k] = 0;
    *pt = x == 0 ? 0 : (neg ? -e : e) + 1;
    *sg = 0;
}
#ifdef AYE_FREESTANDING
/* compatibility for freestanding programs calling libc `ecvt` directly */
uint8_t *aye_fs_ecvt(double, int32_t, int32_t *, int32_t *) __asm__("ecvt");
uint8_t *aye_fs_ecvt(double x, int32_t n, int32_t *pt, int32_t *sg) {
    static uint8_t buf[48];
    aye_std_ecvt(x < 0 ? -x : x, n, buf, pt, sg);
    *sg = x < 0;
    return buf;
}
/* the clocks of the host: `env.aye_clock` (milliseconds) */
AYE_RT uint64_t aye_std_monotonic_ns(void) { return (uint64_t)(aye_js_clock(1) * 1e6); }
AYE_RT int32_t aye_std_realtime(int64_t *ts) {
    double ms = aye_js_clock(0);
    int64_t s = (int64_t)(ms / 1000);
    ts[0] = s;
    ts[1] = (int64_t)((ms - (double)s * 1000) * 1e6);
    return 0;
}
#else
AYE_RT uint64_t aye_std_monotonic_ns(void) {
    int64_t ts[2] = {0, 0};
    aye_rt_clock_gettime(AYE_CLOCK_MONOTONIC, ts);
    return (uint64_t)ts[0] * 1000000000u + (uint64_t)AYE_NSEC(ts[1]);
}
/* std.time.now: the real-time clock into a `struct timespec` of `[2]i64`
   (0, or -1). `clock_gettime`'s clock id is 0 on Linux and macOS, a
   pointer on wasi. */
AYE_RT int32_t aye_std_realtime(int64_t *ts) {
#ifdef __wasm32__
    return aye_rt_clock_gettime(&_CLOCK_REALTIME, ts);
#else
    return aye_rt_clock_gettime(0, ts);
#endif
}
#endif

/* Stack overflow (debug and safe mode): a SIGSEGV/SIGBUS handler, running
   on an alternate signal stack, reports a fault within 1 MiB of the end of
   the thread's stack as `panic: stack overflow`; any other fault crashes
   as it would without the handler. Each thread records the top of its
   stack (an address in its first frame) and its size: the main thread's
   from `getrlimit`, another thread's from `aye_thread_spawn`. The C
   structures differ between macOS and Linux and are written out here. */
#ifdef __APPLE__
#define AYE_SIGBUS 10
#define AYE_SA_FLAGS 0x0041 /* SA_ONSTACK | SA_SIGINFO */
#define AYE_SS_DISABLE 4
#define AYE_SI_ADDR 24
typedef struct { void *sp; size_t size; int flags; } aye_stack_t;
typedef struct { void *action; uint32_t mask; int flags; } aye_sigaction_t;
#else
#define AYE_SIGBUS 7
#define AYE_SA_FLAGS 0x08000004 /* SA_ONSTACK | SA_SIGINFO */
#define AYE_SS_DISABLE 2
#define AYE_SI_ADDR 16
typedef struct { void *sp; int flags; size_t size; } aye_stack_t;
typedef struct { void *action; uint64_t mask[16]; int flags; void *restorer; } aye_sigaction_t;
#endif
#define AYE_SIGSEGV 11
#define AYE_ALTSTACK ((size_t)128 << 10)
extern int aye_rt_sigaltstack(const aye_stack_t *, aye_stack_t *) __asm__(AYE_SYM("sigaltstack"));
extern int aye_rt_sigaction(int, const aye_sigaction_t *, aye_sigaction_t *) __asm__(AYE_SYM("sigaction"));
extern int aye_rt_getrlimit(int, uint64_t *) __asm__(AYE_SYM("getrlimit"));
AYE_DATA _Thread_local __attribute__((unused)) uintptr_t aye_stack_top, aye_stack_size;
AYE_DATA _Thread_local __attribute__((unused)) void *aye_altstack;
/* std.coro: a coroutine (see `aye_coro_init` below). While one runs,
   `aye_stack_top` and `aye_stack_size` are its stack's, so a fault in the
   guard region below its stack is reported as a stack overflow too. */
#define AYE_CORO_GUARD ((size_t)1 << 20)
#define AYE_CORO_MAGIC 0x4f5245434f524f21ull
enum { AYE_CORO_SUSPENDED = 1, AYE_CORO_RUNNING, AYE_CORO_DONE };
typedef struct aye_coro {
    uint64_t magic;
    void *sp;                /* the coroutine's stack pointer while it is suspended */
    void *back;              /* the resumer's while the coroutine runs */
    struct aye_coro *parent; /* the coroutine that resumed it; null: the thread */
    uint8_t *map;            /* the mapping: the guard region, then the stack */
    size_t map_size;
    void (*f)(uint8_t *);
    uint8_t *arg;
    const void *thread;      /* the thread that made it */
    uintptr_t saved_top, saved_size;
    aye_trace_ent *saved_trace;
    uint32_t saved_trace_len, trace_len;
    uint64_t saved_from, from; /* `aye_from` of the resumer and of the coroutine */
    int state;
    aye_trace_ent trace[AYE_TRACE ? AYE_TRACE_MAX : 1];
} aye_coro;
AYE_DATA _Thread_local __attribute__((unused)) aye_coro *aye_coro_current;
AYE_DATA _Thread_local __attribute__((unused)) char aye_coro_thread; /* its address names the thread */
/* Each thread keeps up to AYE_CORO_CACHE freed stacks for the next
   coroutines of the same size, with only their top AYE_CORO_HOT bytes
   still taken (the rest is given back with madvise): making a coroutine
   then needs no system call. */
#define AYE_CORO_CACHE 16
#define AYE_CORO_HOT ((size_t)256 << 10)
extern void *aye_rt_mmap(void *, size_t, int, int, int, int64_t) __asm__(AYE_SYM("mmap"));
extern int aye_rt_munmap(void *, size_t) __asm__(AYE_SYM("munmap"));
extern int aye_rt_mprotect(void *, size_t, int) __asm__(AYE_SYM("mprotect"));
extern int aye_rt_madvise(void *, size_t, int) __asm__(AYE_SYM("madvise"));
AYE_DATA _Thread_local __attribute__((unused)) struct { uint8_t *map; size_t size; } aye_coro_cache[AYE_CORO_CACHE];
AYE_DATA _Thread_local __attribute__((unused)) uint32_t aye_coro_cached;
/* Unmap the stacks the thread keeps (it is ending). */
AYE_RT void aye_coro_drain(void) {
    while (aye_coro_cached) {
        aye_coro_cached--;
        aye_rt_munmap(aye_coro_cache[aye_coro_cached].map, aye_coro_cache[aye_coro_cached].size);
    }
}
static void aye_on_fault(int sig, void *info, void *ctx) {
    (void)ctx;
    uintptr_t addr = *(uintptr_t *)((char *)info + AYE_SI_ADDR);
    uintptr_t near = (uintptr_t)1 << 20;
    uintptr_t lo = aye_stack_top > aye_stack_size ? aye_stack_top - aye_stack_size : 0;
    if (aye_stack_top && addr < aye_stack_top && addr + near >= lo && addr < lo + near) {
        static const char msg[] =
            "panic: stack overflow (deep recursion: run it on a thread with a larger stack, std.thread.spawnWithStack)\n";
        static const char coro_msg[] =
            "panic: stack overflow (deep recursion in a coroutine: create it with a larger stack, std.coro.create)\n";
        aye_rt_fflush(0);
        if (aye_coro_current) aye_rt_write(2, coro_msg, sizeof coro_msg - 1);
        else aye_rt_write(2, msg, sizeof msg - 1);
        aye_rt_abort();
    }
    aye_sigaction_t dfl = {0};
    aye_rt_sigaction(sig, &dfl, 0);
}
/* The current thread's stack has `size` bytes, starting at the caller's
   frame: give it an alternate signal stack for the handler. */
AYE_RT __attribute__((noinline)) void aye_stack_guard(size_t size) {
    if (!AYE_CHECKS) return;
    char here;
    aye_stack_top = (uintptr_t)&here;
    aye_stack_size = size;
    aye_altstack = aye_rt_malloc(AYE_ALTSTACK);
    if (!aye_altstack) return;
    aye_stack_t ss = {0};
    ss.sp = aye_altstack;
    ss.size = AYE_ALTSTACK;
    aye_rt_sigaltstack(&ss, 0);
}
AYE_RT void aye_stack_unguard(void) {
    if (!aye_altstack) return;
    aye_stack_t ss = {0};
    ss.flags = AYE_SS_DISABLE;
    aye_rt_sigaltstack(&ss, 0);
    aye_rt_free(aye_altstack);
    aye_altstack = 0;
}
/* At the start of `main`: the handler, and the main thread's guard. An
   unlimited stack (Linux) is taken as 8 MiB. */
AYE_RT void aye_stack_guard_main(void) {
    if (!AYE_CHECKS) return;
#ifndef __wasm32__ /* no signals and no guard page: a stack overflow traps */
    aye_sigaction_t sa = {0};
    sa.action = (void *)aye_on_fault;
    sa.flags = AYE_SA_FLAGS;
    aye_rt_sigaction(AYE_SIGSEGV, &sa, 0);
    aye_rt_sigaction(AYE_SIGBUS, &sa, 0);
    uint64_t lim[2] = {0, 0};
    size_t size = (size_t)8 << 20;
    if (aye_rt_getrlimit(3, lim) == 0 && lim[0] < ((uint64_t)1 << 40)) size = (size_t)lim[0];
    aye_stack_guard(size);
#endif
}
/* wasm32 has no guard page and no signals: running out of stack is a
   memory trap. Instead each function's prologue (`AYE_STACK_CHECK`, debug
   and safe mode) compares its frame address with the stack, which the link
   puts first (`--stack-first`): it spans addresses 0 to `__global_base`. A
   frame within 64 KiB of address 0, or one that wrapped below it, reports
   the same panic as a native overflow. The stack pointer is reset first,
   as the frame that overflowed may have wrapped it. */
#ifdef __wasm32__
extern char __global_base;
#define AYE_STACK_MARGIN ((uintptr_t)64 << 10)
AYE_RT __attribute__((noinline, noreturn, cold)) void aye_stack_overflow_report(void) {
    static const char msg[] =
        "panic: stack overflow (deep recursion: run it on a thread with a larger stack, std.thread.spawnWithStack)\n";
    aye_rt_fflush(0);
    aye_rt_dprintf(2, "%s", msg);
    aye_rt_abort();
}
AYE_RT __attribute__((noinline, noreturn, cold)) void aye_stack_overflow(void) {
    __asm__ volatile("local.get %0\n\tglobal.set __stack_pointer" ::"r"(&__global_base));
    aye_stack_overflow_report();
}
AYE_RT __attribute__((always_inline)) uintptr_t aye_stack_pointer(void) {
    uintptr_t sp;
    __asm__ volatile("global.get __stack_pointer\n\tlocal.set %0" : "=r"(sp));
    return sp;
}
#define AYE_STACK_CHECK()                                                                         \
    do {                                                                                          \
        if (AYE_CHECKS && AYE_UNLIKELY(aye_stack_pointer() - AYE_STACK_MARGIN >                   \
                                       (uintptr_t)&__global_base - AYE_STACK_MARGIN))             \
            aye_stack_overflow();                                                                 \
    } while (0)
#else
#define AYE_STACK_CHECK() ((void)0)
#endif

/* std.os.onStop: SIGINT and SIGTERM set a flag that `std.os.stopRequested`
   reads; the handler does nothing else. Without SA_RESTART, so a thread
   blocked in `poll` or `accept` when the signal comes returns EINTR. */
AYE_DATA volatile int aye_stop_flag;
static __attribute__((unused)) void aye_on_stop(int sig) { (void)sig; aye_stop_flag = 1; }
AYE_RT void aye_std_on_stop(void) {
#ifndef __wasm32__
    aye_sigaction_t sa = {0};
    sa.action = (void *)aye_on_stop;
    aye_rt_sigaction(2, &sa, 0);
    aye_rt_sigaction(15, &sa, 0);
#endif
}
AYE_RT bool aye_std_stop_requested(void) { return __atomic_load_n(&aye_stop_flag, __ATOMIC_RELAXED) != 0; }

/* std.coverage: the regions of edge counters that clang's
   `-fsanitize-coverage=inline-8bit-counters` (`--coverage`, which also
   defines AYE_COVERAGE) registers from a constructor in each unit before
   `main`. The linker merges the units' counters into one section, so every
   unit reports the same range; ranges that overlap or touch are joined.
   Without `--coverage` there are no regions. */
#ifdef AYE_COVERAGE
#define AYE_COV_MAX 8
AYE_DATA uint8_t *aye_cov_start[AYE_COV_MAX], *aye_cov_stop[AYE_COV_MAX];
AYE_DATA size_t aye_cov_n;
#if !defined(AYE_UNIT) || AYE_UNIT == 0
__attribute__((no_sanitize("coverage"), used)) void __sanitizer_cov_8bit_counters_init(uint8_t *s, uint8_t *e) {
    if (s >= e) return;
    for (size_t i = 0; i < aye_cov_n; i++) {
        if (s <= aye_cov_stop[i] && e >= aye_cov_start[i]) {
            if (s < aye_cov_start[i]) aye_cov_start[i] = s;
            if (e > aye_cov_stop[i]) aye_cov_stop[i] = e;
            return;
        }
    }
    if (aye_cov_n < AYE_COV_MAX) {
        aye_cov_start[aye_cov_n] = s;
        aye_cov_stop[aye_cov_n++] = e;
    }
}
#endif
AYE_RT size_t aye_std_cov_regions(void) { return aye_cov_n; }
AYE_RT size_t aye_std_cov_len(size_t i) { return i < aye_cov_n ? (size_t)(aye_cov_stop[i] - aye_cov_start[i]) : 0; }
AYE_RT uint8_t *aye_std_cov_ptr(size_t i) { return i < aye_cov_n ? aye_cov_start[i] : 0; }
#else
AYE_RT size_t aye_std_cov_regions(void) { return 0; }
AYE_RT size_t aye_std_cov_len(size_t i) { (void)i; return 0; }
AYE_RT uint8_t *aye_std_cov_ptr(size_t i) { (void)i; return 0; }
#endif

/* std.thread and std.sync: pthreads. A `pthread_t` is 8 bytes on macOS and
   Linux; a mutex or condition variable lives on the C heap (128 bytes holds
   either on both), so an Aye value that refers to it can be copied. */
extern int aye_rt_pthread_create(uint64_t *, const void *, void *(*)(void *), void *) __asm__(AYE_SYM("pthread_create"));
extern int aye_rt_pthread_join(uint64_t, void **) __asm__(AYE_SYM("pthread_join"));
extern int aye_rt_pthread_mutex_init(void *, const void *) __asm__(AYE_SYM("pthread_mutex_init"));
extern int aye_rt_pthread_mutex_lock(void *) __asm__(AYE_SYM("pthread_mutex_lock"));
extern int aye_rt_pthread_mutex_unlock(void *) __asm__(AYE_SYM("pthread_mutex_unlock"));
extern int aye_rt_pthread_mutex_destroy(void *) __asm__(AYE_SYM("pthread_mutex_destroy"));
extern int aye_rt_pthread_cond_init(void *, const void *) __asm__(AYE_SYM("pthread_cond_init"));
extern int aye_rt_pthread_cond_wait(void *, void *) __asm__(AYE_SYM("pthread_cond_wait"));
extern int aye_rt_pthread_cond_signal(void *) __asm__(AYE_SYM("pthread_cond_signal"));
extern int aye_rt_pthread_cond_broadcast(void *) __asm__(AYE_SYM("pthread_cond_broadcast"));
extern int aye_rt_pthread_cond_destroy(void *) __asm__(AYE_SYM("pthread_cond_destroy"));
extern int aye_rt_pthread_attr_init(void *) __asm__(AYE_SYM("pthread_attr_init"));
extern int aye_rt_pthread_attr_setstacksize(void *, size_t) __asm__(AYE_SYM("pthread_attr_setstacksize"));
extern int aye_rt_pthread_attr_destroy(void *) __asm__(AYE_SYM("pthread_attr_destroy"));
struct aye_thread_start { void (*f)(uint8_t *); uint8_t *arg; size_t stack; };
static void *aye_thread_main(void *p) {
    struct aye_thread_start s = *(struct aye_thread_start *)p;
    aye_rt_free(p);
    aye_stack_guard(s.stack);
    s.f(s.arg);
    aye_coro_drain();
    aye_stack_unguard();
    return 0;
}
/* Start `f(arg)` on a thread with a stack of at least `stack` bytes: a
   multiple of 64 KiB (macOS wants a multiple of the page size), and at
   least 256 KiB. A `pthread_attr_t` fits in 128 bytes on macOS and Linux. */
AYE_RT bool aye_thread_spawn(void (*f)(uint8_t *), uint8_t *arg, size_t stack, uint64_t *out) {
    if (stack > SIZE_MAX - 0xffff) return false;
    stack = stack < ((size_t)256 << 10) ? (size_t)256 << 10 : (stack + 0xffff) & ~(size_t)0xffff;
    struct aye_thread_start *s = aye_rt_malloc(sizeof *s);
    if (!s) return false;
    s->f = f;
    s->arg = arg;
    s->stack = stack;
    _Alignas(16) unsigned char attr[128];
    aye_rt_pthread_attr_init(attr);
    bool ok = aye_rt_pthread_attr_setstacksize(attr, stack) == 0 && aye_rt_pthread_create(out, attr, aye_thread_main, s) == 0;
    aye_rt_pthread_attr_destroy(attr);
    if (!ok) aye_rt_free(s);
    return ok;
}
AYE_RT void aye_thread_join(uint64_t t) { aye_rt_pthread_join(t, 0); }
AYE_RT __attribute__((noreturn, cold)) void aye_sync_oom(void) {
    aye_rt_fflush(0);
    aye_rt_dprintf(2, "panic: out of memory for a mutex or condition variable\n");
    aye_rt_abort();
}
/* A `Mutex` holds `*slot`, null until the first lock makes it: two threads
   may both make one, and the loser of the compare-and-swap frees its own.
   So `Mutex.init()` is a constant (O1.21). */
static uint8_t *aye_mutex_get(uint8_t **slot) {
    uint8_t *m = __atomic_load_n(slot, __ATOMIC_ACQUIRE);
    if (m) return m;
    uint8_t *n = aye_rt_malloc(128);
    if (!n) aye_sync_oom();
    aye_rt_pthread_mutex_init(n, 0);
    if (__atomic_compare_exchange_n(slot, &m, n, false, __ATOMIC_ACQ_REL, __ATOMIC_ACQUIRE)) return n;
    aye_rt_pthread_mutex_destroy(n);
    aye_rt_free(n);
    return m;
}
AYE_RT void aye_mutex_lock(uint8_t **m) { aye_rt_pthread_mutex_lock(aye_mutex_get(m)); }
AYE_RT void aye_mutex_unlock(uint8_t **m) { aye_rt_pthread_mutex_unlock(aye_mutex_get(m)); }
AYE_RT void aye_mutex_free(uint8_t **m) {
    uint8_t *h = *m;
    if (!h) return;
    aye_rt_pthread_mutex_destroy(h);
    aye_rt_free(h);
}
AYE_RT uint8_t *aye_cond_new(void) {
    void *c = aye_rt_malloc(128);
    if (!c) aye_sync_oom();
    aye_rt_pthread_cond_init(c, 0);
    return c;
}
AYE_RT void aye_cond_wait(uint8_t *c, uint8_t **m) { aye_rt_pthread_cond_wait(c, aye_mutex_get(m)); }
AYE_RT void aye_cond_signal(uint8_t *c) { aye_rt_pthread_cond_signal(c); }
AYE_RT void aye_cond_broadcast(uint8_t *c) { aye_rt_pthread_cond_broadcast(c); }
AYE_RT void aye_cond_free(uint8_t *c) {
    aye_rt_pthread_cond_destroy(c);
    aye_rt_free(c);
}

/* std.coro: stackful coroutines. A coroutine's stack is an mmap'd region
   with AYE_CORO_GUARD bytes of PROT_NONE at its low end (only the pages
   that are used are taken). `aye_coro_switch(save, to)`, assembly per
   target, pushes the callee-saved registers (x19-x28, fp, lr and d8-d15 on
   aarch64; rbx, rbp, r12-r15, MXCSR and the x87 control word on x86_64),
   stores the stack pointer in `*save`, loads `to` and pops them. A new
   coroutine's stack holds such a frame whose return address is
   `aye_coro_start`, which calls `aye_coro_entry(c)` with c and the entry
   point taken from two of the restored registers. The control block is
   allocated by std.coro with the program's allocator. A coroutine runs
   only on the thread that made it: the running coroutine, the stack bounds
   of the overflow check and the error return trace are thread-locals
   switched with it, and the C compiler may keep a thread-local's address
   in a frame across a switch. */
#if defined(__aarch64__)
__asm__(".text\n"
        ".p2align 4\n"
        AYE_SYM("aye_coro_switch") ":\n"
        "    sub sp, sp, #160\n"
        "    stp x19, x20, [sp, #0]\n"
        "    stp x21, x22, [sp, #16]\n"
        "    stp x23, x24, [sp, #32]\n"
        "    stp x25, x26, [sp, #48]\n"
        "    stp x27, x28, [sp, #64]\n"
        "    stp x29, x30, [sp, #80]\n"
        "    stp d8, d9, [sp, #96]\n"
        "    stp d10, d11, [sp, #112]\n"
        "    stp d12, d13, [sp, #128]\n"
        "    stp d14, d15, [sp, #144]\n"
        "    mov x9, sp\n"
        "    str x9, [x0]\n"
        "    mov sp, x1\n"
        "    ldp x19, x20, [sp, #0]\n"
        "    ldp x21, x22, [sp, #16]\n"
        "    ldp x23, x24, [sp, #32]\n"
        "    ldp x25, x26, [sp, #48]\n"
        "    ldp x27, x28, [sp, #64]\n"
        "    ldp x29, x30, [sp, #80]\n"
        "    ldp d8, d9, [sp, #96]\n"
        "    ldp d10, d11, [sp, #112]\n"
        "    ldp d12, d13, [sp, #128]\n"
        "    ldp d14, d15, [sp, #144]\n"
        "    add sp, sp, #160\n"
        "    ret\n"
        ".p2align 4\n"
        AYE_SYM("aye_coro_start") ":\n"
        "    mov x0, x19\n"
        "    blr x20\n"
        "    brk #0\n");
#define AYE_CORO_FRAME 160
#define AYE_CORO_SLOT_ARG 0   /* x19 */
#define AYE_CORO_SLOT_ENTRY 1 /* x20 */
#define AYE_CORO_SLOT_RET 11  /* x30 */
#define AYE_CORO_OK 1
#elif defined(__x86_64__)
__asm__(".text\n"
        ".p2align 4\n"
        AYE_SYM("aye_coro_switch") ":\n"
        "    pushq %rbp\n"
        "    pushq %rbx\n"
        "    pushq %r12\n"
        "    pushq %r13\n"
        "    pushq %r14\n"
        "    pushq %r15\n"
        "    subq $8, %rsp\n"
        "    stmxcsr (%rsp)\n"
        "    fnstcw 4(%rsp)\n"
        "    movq %rsp, (%rdi)\n"
        "    movq %rsi, %rsp\n"
        "    ldmxcsr (%rsp)\n"
        "    fldcw 4(%rsp)\n"
        "    addq $8, %rsp\n"
        "    popq %r15\n"
        "    popq %r14\n"
        "    popq %r13\n"
        "    popq %r12\n"
        "    popq %rbx\n"
        "    popq %rbp\n"
        "    ret\n"
        ".p2align 4\n"
        AYE_SYM("aye_coro_start") ":\n"
        "    movq %r12, %rdi\n"
        "    callq *%r13\n"
        "    ud2\n");
#define AYE_CORO_FRAME 64
#define AYE_CORO_SLOT_ARG 4   /* r12 */
#define AYE_CORO_SLOT_ENTRY 3 /* r13 */
#define AYE_CORO_SLOT_RET 7   /* the return address */
#define AYE_CORO_OK 1
#else
#define AYE_CORO_OK 0
#endif
#if AYE_CORO_OK
extern void aye_coro_switch(void **save, void *to) __asm__(AYE_SYM("aye_coro_switch"));
extern void aye_coro_start(void) __asm__(AYE_SYM("aye_coro_start"));
#endif
#ifdef __APPLE__
#define AYE_MAP_STACK 0x1002 /* MAP_PRIVATE | MAP_ANON */
#define AYE_MADV_FREE 5      /* MADV_FREE */
#else
#define AYE_MAP_STACK 0x4022 /* MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE */
#define AYE_MADV_FREE 4      /* MADV_DONTNEED */
#endif
AYE_RT __attribute__((noreturn, cold)) void aye_coro_panic(const char *msg) {
    aye_rt_fflush(0);
    aye_rt_dprintf(2, "panic: std.coro: %s\n", msg);
    aye_rt_abort();
}
AYE_RT size_t aye_coro_words(void) { return (sizeof(aye_coro) + 7) / 8; }
/* Back to the code that resumed `c`. */
AYE_RT void aye_coro_leave(aye_coro *c) {
#if AYE_CORO_OK
    aye_coro_current = c->parent;
    if (AYE_CHECKS) {
        aye_stack_top = c->saved_top;
        aye_stack_size = c->saved_size;
    }
    if (AYE_TRACE) {
        c->trace_len = aye_trace_len;
        aye_trace_buf = c->saved_trace;
        aye_trace_len = c->saved_trace_len;
        c->from = aye_from;
        aye_from = c->saved_from;
    }
    aye_coro_switch(&c->sp, c->back);
#endif
}
static __attribute__((noreturn, unused)) void aye_coro_entry(aye_coro *c) {
    c->f(c->arg);
    c->state = AYE_CORO_DONE;
    aye_coro_leave(c);
    __builtin_trap();
}
/* A coroutine in `block` (aye_coro_words() words) that runs `f(arg)` on a
   stack of at least `stack` bytes; false when there is no memory for it. */
AYE_RT bool aye_coro_init(uint64_t *block, size_t stack, void (*f)(uint8_t *), uint8_t *arg) {
#if AYE_CORO_OK
    aye_coro *c = (aye_coro *)block;
    if (stack > SIZE_MAX - AYE_CORO_GUARD - 0xffff) return false;
    stack = stack < ((size_t)64 << 10) ? (size_t)64 << 10 : (stack + 0xffff) & ~(size_t)0xffff;
    size_t size = AYE_CORO_GUARD + stack;
    uint8_t *m = 0;
    for (uint32_t i = aye_coro_cached; i-- > 0;) {
        if (aye_coro_cache[i].size == size) {
            m = aye_coro_cache[i].map;
            aye_coro_cache[i] = aye_coro_cache[--aye_coro_cached];
            break;
        }
    }
    if (!m) {
        m = aye_rt_mmap(0, size, 3 /* PROT_READ | PROT_WRITE */, AYE_MAP_STACK, -1, 0);
        if (m == (uint8_t *)-1) return false;
        if (aye_rt_mprotect(m, AYE_CORO_GUARD, 0 /* PROT_NONE */) != 0) {
            aye_rt_munmap(m, size);
            return false;
        }
    }
    __builtin_memset(c, 0, sizeof *c);
    c->magic = AYE_CORO_MAGIC;
    c->map = m;
    c->map_size = size;
    c->f = f;
    c->arg = arg;
    c->thread = &aye_coro_thread;
    c->state = AYE_CORO_SUSPENDED;
    void **frame = (void **)(m + size - AYE_CORO_FRAME);
    __builtin_memset(frame, 0, AYE_CORO_FRAME);
#if defined(__x86_64__)
    ((uint32_t *)frame)[0] = 0x1f80; /* MXCSR: all exceptions masked, round to nearest */
    ((uint16_t *)frame)[2] = 0x037f; /* x87: the same */
#endif
    frame[AYE_CORO_SLOT_ARG] = c;
    frame[AYE_CORO_SLOT_ENTRY] = (void *)aye_coro_entry;
    frame[AYE_CORO_SLOT_RET] = (void *)aye_coro_start;
    c->sp = frame;
    return true;
#else
    (void)block, (void)stack, (void)f, (void)arg;
    aye_coro_panic("coroutines are not supported on this target");
#endif
}
AYE_RT void aye_coro_resume(uint64_t *block) {
#if AYE_CORO_OK
    aye_coro *c = (aye_coro *)block;
    if (AYE_CHECKS) {
        if (c->magic != AYE_CORO_MAGIC) aye_coro_panic("resume of a coroutine that was freed");
        if (c->state == AYE_CORO_DONE) aye_coro_panic("resume of a coroutine that has finished");
        if (c->state == AYE_CORO_RUNNING) aye_coro_panic("resume of a coroutine that is running");
        if (c->thread != &aye_coro_thread) aye_coro_panic("resume of a coroutine on another thread than the one that made it");
        c->saved_top = aye_stack_top;
        c->saved_size = aye_stack_size;
        aye_stack_top = (uintptr_t)(c->map + c->map_size);
        aye_stack_size = c->map_size - AYE_CORO_GUARD;
    }
    if (AYE_TRACE) {
        c->saved_trace = aye_trace_buf;
        c->saved_trace_len = aye_trace_len;
        aye_trace_buf = c->trace;
        aye_trace_len = c->trace_len;
        c->saved_from = aye_from;
        aye_from = c->from;
    }
    c->parent = aye_coro_current;
    c->state = AYE_CORO_RUNNING;
    aye_coro_current = c;
    aye_coro_switch(&c->back, c->sp);
#endif
}
AYE_RT void aye_coro_yield(void) {
    aye_coro *c = aye_coro_current;
    if (AYE_CHECKS && !c) aye_coro_panic("yield outside a coroutine");
    c->state = AYE_CORO_SUSPENDED;
    aye_coro_leave(c);
}
AYE_RT bool aye_coro_done(uint64_t *block) {
    aye_coro *c = (aye_coro *)block;
    if (AYE_CHECKS && c->magic != AYE_CORO_MAGIC) aye_coro_panic("isDone of a coroutine that was freed");
    return c->state == AYE_CORO_DONE;
}
AYE_RT void aye_coro_free(uint64_t *block) {
    aye_coro *c = (aye_coro *)block;
    if (AYE_CHECKS) {
        if (c->magic != AYE_CORO_MAGIC) aye_coro_panic("deinit of a coroutine that was freed");
        if (c->state == AYE_CORO_RUNNING) aye_coro_panic("deinit of a coroutine that is running");
    }
    c->magic = 0;
    if (aye_coro_cached == AYE_CORO_CACHE) {
        aye_rt_munmap(c->map, c->map_size);
        return;
    }
    if (c->map_size - AYE_CORO_GUARD > AYE_CORO_HOT) {
        aye_rt_madvise(c->map + AYE_CORO_GUARD, c->map_size - AYE_CORO_GUARD - AYE_CORO_HOT, AYE_MADV_FREE);
    }
    aye_coro_cache[aye_coro_cached].map = c->map;
    aye_coro_cache[aye_coro_cached].size = c->map_size;
    aye_coro_cached++;
}
"#;

/// How functions and data are declared. The C is one translation unit, or
/// (`Parts::split`) a header and several units that each define
/// `AYE_UNIT` to their index before they include it: then the functions
/// of the program are not `static`, so that units can call each other,
/// and the data that the runtime and the program share (globals, tables,
/// vtables, the runtime's state) is defined in unit 0 and `extern` in the
/// others. The runtime's functions stay `static`, a copy in each unit.
const LINKAGE: &str = r#"#ifndef AYE_UNIT
#define AYE_FN static
#define AYE_DATA static
#define AYE_INIT(...) = __VA_ARGS__
#elif AYE_UNIT == 0
#define AYE_FN __attribute__((visibility("hidden")))
#define AYE_DATA __attribute__((visibility("hidden")))
#define AYE_INIT(...) = __VA_ARGS__
#else
#define AYE_FN __attribute__((visibility("hidden")))
#define AYE_DATA extern __attribute__((visibility("hidden")))
#define AYE_INIT(...)
#endif
"#;

/// Below this many functions the C is compiled as one translation unit:
/// splitting it gains nothing.
const SPLIT_MIN_FUNCS: usize = 200;

/// Where the function definitions are in the generated C, so that it can
/// be compiled as several translation units (`split`).
#[derive(Default)]
pub struct Parts {
    /// The start of each function definition, and the `#line` that gives
    /// its first line the source position it has in the one-unit C.
    funcs: Vec<(usize, String)>,
    /// The same for what follows the last function (`main`).
    tail: (usize, String),
}

impl Parts {
    /// The C `c` (from `emit`) as a header, which a unit includes as
    /// `header`, and at most `k` units that each define a contiguous run
    /// of the functions, balanced by size (unit 0 also has `main`). A
    /// function whose C is at most `small` bytes is instead defined `static
    /// inline` at the end of the header, a copy in each unit that calls it.
    /// `None` when the program has too few functions to gain from it.
    pub fn split(
        &self,
        c: &str,
        header: &str,
        k: usize,
        small: usize,
    ) -> Option<(String, Vec<String>)> {
        if k < 2 || self.funcs.len() < SPLIT_MIN_FUNCS {
            return None;
        }
        let first = self.funcs[0].0;
        let total = self.tail.0 - first;
        let mut inline = String::new();
        let mut sigs = std::collections::HashSet::new();
        let mut units: Vec<String> = Vec::new();
        let mut moved = false;
        for (i, (start, line)) in self.funcs.iter().enumerate() {
            let end = self.funcs.get(i + 1).map_or(self.tail.0, |f| f.0);
            let body = &c[*start..end];
            if end - start <= small && body.starts_with("\nAYE_FN ") {
                let sig = &body[1..body.find(" {\n").unwrap()];
                sigs.insert(sig);
                inline.push_str(line);
                inline.push_str("\nstatic inline ");
                inline.push_str(&body["\nAYE_FN ".len()..]);
                moved = true;
                continue;
            }
            // A new unit once this one has its share of the bodies.
            if units.is_empty() || ((start - first) * k >= total * units.len() && units.len() < k) {
                units.push(format!(
                    "#define AYE_UNIT {}\n#include \"{header}\"\n{line}",
                    units.len()
                ));
            } else if moved {
                units.last_mut().unwrap().push_str(line);
            }
            moved = false;
            units.last_mut().unwrap().push_str(body);
        }
        units[0].push_str(&self.tail.1);
        units[0].push_str(&c[self.tail.0..]);
        let mut h = String::with_capacity(first + inline.len());
        for l in c[..first].split_inclusive('\n') {
            match l.strip_suffix(";\n").filter(|sig| sigs.contains(sig)) {
                Some(sig) => {
                    h.push_str("static inline ");
                    h.push_str(&sig["AYE_FN ".len()..]);
                    h.push_str(";\n");
                }
                None => h.push_str(l),
            }
        }
        h.push_str(&inline);
        Some((h, units))
    }
}

/// Emit the C translation unit for `p`. `files` are the Aye source names
/// (indexed by `Span::file`) used in `#line` directives and panic messages;
/// `checks` enables runtime checks, `trace` the error return trace (debug
/// mode) and `track` the leak, double-free and use-after-free checks of
/// `General` (debug mode, or `--leak-check`). With `tests`, `main` runs one
/// test instead of `aye_f_main`.
pub fn emit(
    p: &Program,
    files: &[String],
    checks: bool,
    trace: bool,
    track: bool,
    tests: bool,
) -> (String, Parts) {
    let files = files.iter().map(|f| c_str(f.as_bytes())).collect();
    let mut g = Gen {
        out: String::new(),
        parts: Parts::default(),
        last_line: None,
        files,
        trace,
        checks,
        mode_checks: checks,
        enum_names: Vec::new(),
        loops: Vec::new(),
        next_label: 0,
        layout: p.layout,
        // `trace` is on in debug mode only.
        join: checks && !trace,
        joined: std::cell::Cell::new(0),
        at: Span::new(1, 1),
        from: false,
    };
    g.program(p, checks, track, tests);
    (g.out, g.parts)
}

/// A struct or function name as a C identifier. An instance of a generic
/// (`Pool(Node)`) starts with `0`, which no Aye name does, and has `_`
/// doubled and other characters as `_` and two hex digits.
fn c_name(name: &str) -> String {
    if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return name.to_string();
    }
    let mut s = String::from("0");
    for c in name.chars() {
        match c {
            '_' => s.push_str("__"),
            c if c.is_ascii_alphanumeric() => s.push(c),
            c => {
                let _ = write!(s, "_{:02x}", c as u32);
            }
        }
    }
    s
}

/// The C symbol of an `extern fn`: its name without the module.
fn extern_symbol(name: &str) -> &str {
    name.rsplit("::").next().unwrap()
}

/// C name of the Aye function `name`: `f`, `Struct.method`, an instance
/// (`max(i64)`, `Box(i64).map(f64)`) or `test#N`.
fn fn_name(name: &str) -> String {
    if let Some(n) = name
        .rsplit("::")
        .next()
        .and_then(|n| n.strip_prefix("test#"))
    {
        return format!("aye_t_{n}");
    }
    // The last `.` outside parentheses: `Box(i64).map(std.fs.File)`.
    let mut depth = 0i32;
    let dot = name.char_indices().rev().find(|&(_, c)| {
        match c {
            ')' => depth += 1,
            '(' => depth -= 1,
            _ => {}
        }
        c == '.' && depth == 0
    });
    match dot.map(|(i, _)| (&name[..i], &name[i + 1..])) {
        Some((s, m)) => {
            let s = c_name(s);
            format!("aye_m_{}{s}_{}", s.len(), c_name(m))
        }
        None => format!("aye_f_{}", c_name(name)),
    }
}

/// C names of the vtable of struct `s` for interface `i`, and of the thunk
/// for its method `m`.
fn vtable_name(i: &str, s: &str) -> String {
    let i = c_name(i);
    format!("aye_vt_{}{i}_{}", i.len(), c_name(s))
}

fn thunk_name(i: &str, s: &str, m: &str) -> String {
    let (i, s) = (c_name(i), c_name(s));
    format!("aye_th_{}{i}_{}{s}_{m}", i.len(), s.len())
}

struct Gen {
    out: String,
    parts: Parts,
    /// The last `#line`: its line, its file, and where the line after it
    /// starts in `out`.
    last_line: Option<(u32, usize, usize)>,
    /// The source file names as C string literals.
    files: Vec<String>,
    trace: bool,
    /// Emit runtime checks: not in `fast` mode, nor in a `@setSafety(false)`
    /// block.
    checks: bool,
    /// The build mode has runtime checks (not `fast`).
    mode_checks: bool,
    /// For each enclosing loop: the label `continue` jumps to, if any.
    loops: Vec<Option<String>>,
    /// Each enum's variant names, for `@tagName`.
    enum_names: Vec<(String, Vec<String>)>,
    next_label: usize,
    /// The target's integer widths.
    layout: Layout,
    /// A failed check jumps to one panic call per kind at the end of the
    /// function (`AYE_PANIC_GO`): safe mode. Debug mode keeps a call at
    /// each check, where a debugger stops.
    join: bool,
    /// The kinds of panic the current function jumps to (`PANIC_MSG`,
    /// `PANIC_INDEX`, `PANIC_SLICE`), for the calls at its end.
    joined: std::cell::Cell<u8>,
    /// The position of the statement being written.
    at: Span,
    /// Does the function being written keep `aye_from`?
    from: bool,
}

/// The kinds of panic call at the end of a function (`Gen::joined`).
const PANIC_MSG: u8 = 1;
const PANIC_INDEX: u8 = 2;
const PANIC_SLICE: u8 = 4;

const C_KEYWORDS: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else",
    "enum", "extern", "float", "for", "goto", "if", "inline", "int", "long", "register",
    "restrict", "return", "short", "signed", "sizeof", "static", "struct", "switch", "typedef",
    "union", "unsigned", "void", "volatile", "while", "bool",
];

/// C name of a struct field (C keywords get a trailing underscore).
fn c_field(name: &str) -> String {
    if C_KEYWORDS.contains(&name) {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

fn c_str(bytes: &[u8]) -> String {
    let mut s = String::from("\"");
    let mut prev = 0u8;
    for &b in bytes {
        match b {
            // `??(`, `??/` ... are trigraphs: clang warns about them, so break every `??`.
            b'?' if prev == b'?' => s.push_str("\\?"),
            b'"' => s.push_str("\\\""),
            b'\\' => s.push_str("\\\\"),
            b'\n' => s.push_str("\\n"),
            b'\t' => s.push_str("\\t"),
            0x20..=0x7e => s.push(b as char),
            _ => {
                let _ = write!(s, "\\{b:03o}");
            }
        }
        prev = b;
    }
    s.push('"');
    s
}

/// Integer constant as a C expression of type `long long` or `unsigned long long`.
fn c_int(v: i128) -> String {
    if v == i64::MIN as i128 {
        "(-9223372036854775807LL - 1)".to_string()
    } else if v < 0 {
        format!("({v}LL)")
    } else if v <= i64::MAX as i128 {
        format!("{v}LL")
    } else {
        format!("{v}ULL")
    }
}

fn c_float(v: f64) -> String {
    let s = format!("{v:?}");
    if s.contains(['.', 'e', 'E']) {
        s
    } else {
        format!("{s}.0")
    }
}

fn int_c(it: IntTy) -> &'static str {
    match it {
        IntTy::I8 => "int8_t",
        IntTy::I16 => "int16_t",
        IntTy::I32 => "int32_t",
        IntTy::I64 => "int64_t",
        IntTy::Isize => "intptr_t",
        IntTy::U8 => "uint8_t",
        IntTy::U16 => "uint16_t",
        IntTy::U32 => "uint32_t",
        IntTy::U64 => "uint64_t",
        IntTy::Usize => "size_t",
    }
}

fn mangle(t: &Type) -> String {
    match t {
        Type::Int(i) => i.name().to_string(),
        Type::Float(FloatTy::F32) => "f32".into(),
        Type::Float(FloatTy::F64) => "f64".into(),
        Type::Bool => "bool".into(),
        Type::Void | Type::Never => "void".into(),
        Type::Array(e, n) => format!("A{n}_{}", mangle(e)),
        Type::Simd(e, n) => format!("V{n}_{}", mangle(e)),
        // `[]T` and `[]mut T` share one C type.
        Type::Slice(e, _) => format!("S_{}", mangle(e)),
        Type::CPtr(e) => format!("P_{}", mangle(e)),
        // `*T` and `*mut T` too (`E!*mut T` is returned as `E!*T`).
        Type::Ptr(e, _) => format!("R_{}", mangle(e)),
        Type::Optional(e) => format!("O_{}", mangle(e)),
        Type::Struct(n) => format!("s_{}", c_name(n)),
        Type::Enum(n) => format!("e_{}", c_name(n)),
        // Every error set is a `uint16_t`, so the set is not part of the name.
        Type::ErrorSet(_) => "err".into(),
        Type::ErrorUnion(_, t) => format!("U_{}", mangle(t)),
        Type::Dyn(i) => format!("D_{}", c_name(i)),
        Type::Builtin(b) => b.c_name().into(),
        // Each part with its length first, so that the name is unambiguous.
        Type::Fn(params, ret) => {
            let parts: String = params
                .iter()
                .chain([&**ret])
                .map(|t| {
                    let m = mangle(t);
                    format!("{}{m}", m.len())
                })
                .collect();
            format!("F{}_{parts}", params.len())
        }
        Type::Param(..) | Type::Error => unreachable!(),
    }
}

fn c_type(t: &Type) -> String {
    match t {
        Type::Int(i) => int_c(*i).into(),
        Type::Float(FloatTy::F32) => "float".into(),
        Type::Float(FloatTy::F64) => "double".into(),
        Type::Bool => "bool".into(),
        Type::Void | Type::Never => "void".into(),
        Type::ErrorSet(_) => "uint16_t".into(),
        Type::CPtr(e) | Type::Ptr(e, _) => format!("{}*", c_type(e)),
        Type::Optional(e) if is_ptr_optional(t) => c_type(e),
        Type::Array(..)
        | Type::Simd(..)
        | Type::Slice(..)
        | Type::Struct(_)
        | Type::Enum(_)
        | Type::Optional(_)
        | Type::ErrorUnion(..)
        | Type::Dyn(_)
        | Type::Builtin(_)
        | Type::Fn(..) => format!("aye_{}", mangle(t)),
        Type::Param(..) | Type::Error => unreachable!(),
    }
}

/// Is `t` an `extern union`?
fn is_union(p: &Program, t: &Type) -> bool {
    matches!(t, Type::Struct(n) if p.structs.iter().any(|s| s.name == *n && s.is_union))
}

/// Types emitted as a C struct (or union).
fn is_composite(t: &Type) -> bool {
    match t {
        Type::Array(..)
        | Type::Slice(..)
        | Type::Struct(_)
        | Type::Enum(_)
        | Type::ErrorUnion(..)
        | Type::Dyn(_) => true,
        Type::Optional(_) => !is_ptr_optional(t),
        _ => false,
    }
}

/// The size in bytes of a lane of a `simd` (a number).
fn lane_size(t: &Type, l: Layout) -> usize {
    match t {
        Type::Int(it) => it.bits(l) as usize / 8,
        Type::Float(FloatTy::F32) => 4,
        _ => 8,
    }
}

/// The unsigned C type of the width of `it`.
fn uint_c(it: IntTy, l: Layout) -> &'static str {
    match it.bits(l) {
        8 => "uint8_t",
        16 => "uint16_t",
        32 => "uint32_t",
        _ => "uint64_t",
    }
}

/// `add`, `sub` or `mul`: the name of the `__builtin_*_overflow` of `op`.
fn overflow_builtin(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "add",
        BinOp::Sub => "sub",
        _ => "mul",
    }
}

/// An integer constant of type `it`.
fn c_int_of(v: i128, it: IntTy) -> String {
    if (-(1i128 << 31) < v) && (v < (1i128 << 31)) {
        format!("(({}){v})", int_c(it))
    } else {
        format!("(({}){})", int_c(it), c_int(v))
    }
}

/// A float constant of type `ft`.
/// C for "the float `v` converts to `it`": `IntTy::float_bounds`, the rule
/// of constant evaluation, as two comparisons in `double` (an `f32` widens
/// exactly, and every bound is exact in `double`).
fn float_fits_c(v: &str, it: IntTy, l: Layout) -> String {
    let (lo, closed, hi) = it.float_bounds(l);
    let op = if closed { ">=" } else { ">" };
    format!(
        "(double){v} {op} {} && (double){v} < {}",
        c_float(lo),
        c_float(hi)
    )
}

fn c_float_of(v: f64, ft: FloatTy) -> String {
    match ft {
        FloatTy::F32 => format!("((float){})", c_float(v)),
        FloatTy::F64 => c_float(v),
    }
}

/// The C name of the global `name`.
fn global_name(name: &str) -> String {
    format!("aye_g_{}", c_name(name))
}

/// Does `rv` run a function of the program or of std?
fn is_call(rv: &Rvalue) -> bool {
    matches!(
        rv,
        Rvalue::Call {
            is_extern: false,
            ..
        } | Rvalue::CallValue { .. }
            | Rvalue::DynCall { .. }
    )
}

/// A position for the runtime: the line with the file index in its upper
/// bits, and the column.
fn line_col(span: Span) -> String {
    let col = (span.file as u32) << 16 | span.col.min(0xffff);

    format!("{}, {}", span.line, col as i32)
}

#[cfg(test)]
mod line_col_tests {
    use super::*;

    #[test]
    fn the_file_index_is_in_the_upper_half_of_the_column() {
        let at = |file, col| {
            line_col(Span {
                line: 473,
                col,
                file,
            })
        };
        assert_eq!(at(0, 14), "473, 14");
        assert_eq!(at(2589, 14), format!("473, {}", (2589 << 16) | 14));
        assert_eq!(
            at(40000, 70000),
            format!("473, {}", (40000u32 << 16 | 0xffff) as i32)
        );
    }
}

impl Gen {
    /// Where a part of the C starts (`Parts`), and the `#line` that keeps
    /// its source positions when it follows other C.
    fn part(&self) -> (usize, String) {
        let pos = self.out.len();
        let line = match self.last_line {
            Some((n, file, at)) => {
                let n = n as usize + self.out[at..].matches('\n').count();
                format!("#line {n} {}\n", self.files[file])
            }
            None => String::new(),
        };
        (pos, line)
    }

    fn line(&mut self, indent: usize, s: &str) {
        for _ in 0..indent {
            self.out.push_str("    ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn program(&mut self, p: &Program, checks: bool, track: bool, tests: bool) {
        self.enum_names = p
            .enums
            .iter()
            .map(|e| {
                (
                    e.name.clone(),
                    e.variants.iter().map(|v| v.name.clone()).collect(),
                )
            })
            .collect();
        self.out
            .push_str("/* Generated by the Aye stage0 compiler. Do not edit. */\n");
        let _ = writeln!(self.out, "#define AYE_CHECKS {}", checks as u8);
        let _ = writeln!(self.out, "#define AYE_TRACE {}", self.trace as u8);
        let _ = writeln!(self.out, "#define AYE_TRACK {}", track as u8);
        self.out.push_str(LINKAGE);
        let _ = writeln!(
            self.out,
            "AYE_DATA const char *const aye_files[] AYE_INIT({{{}}});",
            self.files.join(", ")
        );
        let names: Vec<String> = std::iter::once("\"\"".to_string())
            .chain(p.errors.iter().map(|n| c_str(n.as_bytes())))
            .collect();
        let _ = writeln!(
            self.out,
            "AYE_DATA const char *const aye_error_names[] AYE_INIT({{{}}});",
            names.join(", ")
        );
        self.out.push_str(PRELUDE);
        self.types(p);
        // The vtable type of each interface: one function pointer per method.
        for i in &p.ifaces {
            let mut s = format!("struct aye_VT_{} {{", c_name(&i.name));
            for m in &i.methods {
                let params: String = m
                    .params
                    .iter()
                    .map(|t| format!(", {}", c_type(t)))
                    .collect();
                let _ = write!(
                    s,
                    " {} (*{})(void *{params});",
                    c_type(&m.ret),
                    c_field(&m.name)
                );
            }
            s.push_str(" };");
            self.line(0, &s);
        }

        self.out.push('\n');
        // Modules that declare the same C function share one declaration.
        let mut declared = HashSet::new();
        for e in &p.externs {
            let mut params: Vec<String> = e.params.iter().map(c_type).collect();
            if e.variadic {
                params.push("...".to_string());
            }
            let params = if params.is_empty() {
                "void".to_string()
            } else {
                params.join(", ")
            };
            let decl = format!(
                "extern {} {}({params}){};",
                c_type(&e.ret),
                extern_symbol(&e.name),
                if e.noreturn {
                    " __attribute__((noreturn))"
                } else {
                    ""
                }
            );
            if declared.insert(decl.clone()) {
                self.line(0, &decl);
            }
        }
        // Prototypes come before the globals, whose values can be functions.
        for f in &p.funcs {
            let sig = self.signature(f);
            let _ = writeln!(self.out, "{sig};");
        }
        for g in &p.globals {
            let init = const_init(p, &g.value, &g.ty);
            let _ = writeln!(
                self.out,
                "AYE_DATA __attribute__((unused)) {} {} AYE_INIT({init});",
                c_type(&g.ty),
                global_name(&g.name)
            );
        }
        for (i, s) in &p.vtables {
            self.vtable(p, i, s);
        }
        // A struct used as an `Allocator`: thunks from the runtime's vtable
        // to its `alloc` and `free` (the position is not passed on).
        for s in &p.alloc_impls {
            if !p.funcs.iter().any(|x| x.name == format!("{s}.alloc")) {
                continue;
            }
            let (a, fr) = (
                fn_name(&format!("{s}.alloc")),
                fn_name(&format!("{s}.free")),
            );
            let (st, n) = (c_type(&Type::Struct(s.clone())), c_name(s));
            let _ = writeln!(
                self.out,
                "static __attribute__((unused)) void *aye_at_alloc_{n}(void *self, size_t size, size_t align, int line, int col) {{ return {a}(({st} *)self, size, align); }}"
            );
            let _ = writeln!(
                self.out,
                "static __attribute__((unused)) void aye_at_free_{n}(void *self, void *p, size_t size, int line, int col) {{ {fr}(({st} *)self, (uint8_t *)p, size); }}"
            );
            let _ = writeln!(
                self.out,
                "AYE_DATA const aye_alloc_vt aye_at_vt_{n} AYE_INIT({{aye_at_alloc_{n}, aye_at_free_{n}}});"
            );
        }
        for f in &p.funcs {
            let part = self.part();
            self.parts.funcs.push(part);
            self.func(f);
        }
        self.parts.tail = self.part();
        if tests {
            self.out.push_str("\nint main(int argc, char **argv) {\n    int n = 0;\n    aye_argc = argc;\n    aye_argv = argv;\n    aye_stack_guard_main();\n    if (argc != 2) return 2;\n");
            self.out.push_str("    for (const char *s = argv[1]; *s; s++) n = n * 10 + (*s - '0');\n    switch (n) {\n");
            for i in 0..p.tests.len() {
                let _ = writeln!(
                    self.out,
                    "    case {i}: return aye_test_end(aye_t_{i}().err);"
                );
            }
            self.out.push_str("    }\n    return 2;\n}\n");
            return;
        }
        // Only a freestanding program can lack `main` (it exports functions).
        let Some(main) = p.funcs.iter().find(|f| f.is_main) else {
            return;
        };
        if let Type::ErrorUnion(..) = main.ret {
            let _ = write!(
                self.out,
                "\nint main(int argc, char **argv) {{\n    aye_argc = argc;\n    aye_argv = argv;\n    aye_stack_guard_main();\n    {} r = aye_f_main();\n    return r.err ? aye_main_error(r.err) : 0;\n}}\n",
                c_type(&main.ret)
            );
        } else {
            self.out.push_str("\nint main(int argc, char **argv) {\n    aye_argc = argc;\n    aye_argv = argv;\n    aye_stack_guard_main();\n    aye_f_main();\n    return 0;\n}\n");
        }
    }

    /// The vtable of struct `s` for interface `i`, and a thunk per method that
    /// passes the data pointer as the method's receiver.
    fn vtable(&mut self, p: &Program, i: &str, s: &str) {
        let iface = p.ifaces.iter().find(|x| x.name == i).unwrap();
        let mut thunks = Vec::new();
        for m in &iface.methods {
            let f = p
                .funcs
                .iter()
                .find(|f| f.name == format!("{s}.{}", m.name))
                .unwrap();
            let st = c_type(&Type::Struct(s.to_string()));
            let recv = match f.locals[f.params[0]].ty {
                Type::Ptr(..) => format!("({st} *)self"),
                _ => format!("*({st} *)self"),
            };
            let params: String = m
                .params
                .iter()
                .enumerate()
                .map(|(k, t)| format!(", {} a{k}", c_type(t)))
                .collect();
            let args: String = (0..m.params.len()).map(|k| format!(", a{k}")).collect();
            let ret = if m.ret == Type::Void { "" } else { "return " };
            let th = thunk_name(i, s, &m.name);
            let _ = writeln!(
                self.out,
                "static __attribute__((unused)) {} {th}(void *self{params}) {{ {ret}{}({recv}{args}); }}",
                c_type(&m.ret),
                fn_name(&f.name)
            );
            thunks.push(th);
        }
        let _ = writeln!(
            self.out,
            "AYE_DATA const struct aye_VT_{} {} AYE_INIT({{{}}});",
            c_name(i),
            vtable_name(i, s),
            thunks.join(", ")
        );
    }

    /// Typedefs for every array, slice and struct type, in dependency order.
    fn types(&mut self, p: &Program) {
        let mut all: Vec<Type> = Vec::new();
        let mut seen = HashSet::new();
        let mut add = |t: &Type, all: &mut Vec<Type>| collect_type(t, &mut seen, all);
        add(
            &Type::Slice(Box::new(Type::Int(IntTy::U8)), false),
            &mut all,
        );
        for s in &p.structs {
            add(&Type::Struct(s.name.clone()), &mut all);
            for (_, t) in &s.fields {
                add(t, &mut all);
            }
        }
        for e in &p.enums {
            add(&Type::Enum(e.name.clone()), &mut all);
            for (_, t) in e.variants.iter().flat_map(|v| &v.fields) {
                add(t, &mut all);
            }
        }
        for e in &p.externs {
            for t in e.params.iter().chain(std::iter::once(&e.ret)) {
                add(t, &mut all);
            }
        }
        for g in &p.globals {
            add(&g.ty, &mut all);
        }
        for f in &p.funcs {
            add(&f.ret, &mut all);
            for l in &f.locals {
                add(&l.ty, &mut all);
            }
            let mut sized = Vec::new();
            sizeof_types(&f.body, &mut sized);
            for t in &sized {
                add(t, &mut all);
            }
        }
        for m in p.ifaces.iter().flat_map(|i| &i.methods) {
            for t in m.params.iter().chain(std::iter::once(&m.ret)) {
                add(t, &mut all);
            }
        }
        // Types that differ only in their error sets share one C type.
        let mut names = HashSet::new();
        let composite: Vec<&Type> = all
            .iter()
            .filter(|t| is_composite(t) && names.insert(c_type(t)))
            .collect();
        self.out.push('\n');
        for t in &composite {
            let n = c_type(t);
            let kind = if is_union(p, t) { "union" } else { "struct" };
            let _ = writeln!(self.out, "typedef {kind} {n} {n};");
        }
        // `simd[N]T`: a C vector (of `int8_t` for a mask), at most 16-byte
        // aligned, as allocators align.
        let mut vecs = HashSet::new();
        for t in all.iter().filter(|t| matches!(t, Type::Simd(..))) {
            let Type::Simd(e, n) = t else { unreachable!() };
            let n = *n as usize;
            let (lane, size) = if **e == Type::Bool {
                ("int8_t".to_string(), n)
            } else {
                (c_type(e), n * lane_size(e, self.layout))
            };
            if vecs.insert(c_type(t)) {
                let _ = writeln!(
                    self.out,
                    "typedef {lane} {} __attribute__((vector_size({size}), aligned({})));",
                    c_type(t),
                    size.min(16)
                );
            }
        }
        // Function pointer types, after the types they name (`all` lists a
        // type after its parts) and before the structs that hold them.
        let mut fns = HashSet::new();
        for t in all.iter().filter(|t| matches!(t, Type::Fn(..))) {
            let Type::Fn(params, ret) = t else {
                unreachable!()
            };
            let n = c_type(t);
            if fns.insert(n.clone()) {
                let ps: Vec<String> = params.iter().map(c_type).collect();
                let ps = if ps.is_empty() {
                    "void".to_string()
                } else {
                    ps.join(", ")
                };
                let _ = writeln!(self.out, "typedef {} (*{n})({ps});", c_type(ret));
            }
        }
        // Definitions: a type's by-value components must be complete first.
        let mut done = HashSet::new();
        for t in &composite {
            self.define(t, p, &mut done);
        }
    }

    fn define(&mut self, t: &Type, p: &Program, done: &mut HashSet<String>) {
        if !is_composite(t) || !done.insert(c_type(t)) {
            return;
        }
        let name = c_type(t);
        match t {
            Type::Array(e, n) => {
                self.define(e, p, done);
                let _ = writeln!(self.out, "struct {name} {{ {} a[{n}]; }};", c_type(e));
            }
            Type::Slice(e, _) => {
                let _ = writeln!(
                    self.out,
                    "struct {name} {{ {}* ptr; size_t len; }};",
                    c_type(e)
                );
            }
            Type::Dyn(i) => {
                let _ = writeln!(
                    self.out,
                    "struct {name} {{ void *ptr; const struct aye_VT_{} *vt; }};",
                    c_name(i)
                );
            }
            Type::Struct(sname) => {
                let def = p.structs.iter().find(|s| s.name == *sname).unwrap();
                for (_, ft) in &def.fields {
                    self.define(ft, p, done);
                }
                let mut s = format!(
                    "{} {name} {{",
                    if def.is_union { "union" } else { "struct" }
                );
                for (fname, ft) in &def.fields {
                    let _ = write!(s, " {} {};", c_type(ft), c_field(fname));
                }
                s.push_str(" };");
                self.line(0, &s);
            }
            // The payload first, at offset 0 (aligned), then the flag, as
            // Zig lays out `?T`.
            Type::Optional(e) => {
                self.define(e, p, done);
                let _ = writeln!(
                    self.out,
                    "struct {name} {{ {} val; bool has; }};",
                    c_type(e)
                );
            }
            // The payload first, at offset 0 (aligned), then the error value
            // (0: no error), as Zig lays out `E!T`: a copy of the result
            // never starts with the 2-byte error and its padding.
            Type::ErrorUnion(_, e) if **e == Type::Void => {
                let _ = writeln!(self.out, "struct {name} {{ uint16_t err; }};");
            }
            Type::ErrorUnion(_, e) => {
                self.define(e, p, done);
                let _ = writeln!(
                    self.out,
                    "struct {name} {{ {} val; uint16_t err; }};",
                    c_type(e)
                );
            }
            // Tag, then a union with one struct per variant that has a payload.
            Type::Enum(ename) => {
                let def = p.enums.iter().find(|e| e.name == *ename).unwrap();
                for (_, ft) in def.variants.iter().flat_map(|v| &v.fields) {
                    self.define(ft, p, done);
                }
                let mut s = format!("struct {name} {{ uint32_t tag;");
                if def.variants.iter().any(|v| !v.fields.is_empty()) {
                    s.push_str(" union {");
                    for v in def.variants.iter().filter(|v| !v.fields.is_empty()) {
                        s.push_str(" struct {");
                        for (fname, ft) in &v.fields {
                            let _ = write!(s, " {} {};", c_type(ft), c_field(fname));
                        }
                        let _ = write!(s, " }} {};", c_field(&v.name));
                    }
                    s.push_str(" } u;");
                }
                s.push_str(" };");
                self.line(0, &s);
            }
            _ => unreachable!(),
        }
    }

    fn local_name(f: &Func, id: LocalId) -> String {
        match &f.locals[id].name {
            Some(n) if f.locals[id].global => global_name(n),
            Some(n) => format!("{n}_{id}"),
            None => format!("t{id}"),
        }
    }

    fn signature(&self, f: &Func) -> String {
        let params: Vec<String> = f
            .params
            .iter()
            .map(|&id| format!("{} {}", c_type(&f.locals[id].ty), Self::local_name(f, id)))
            .collect();
        let params = if params.is_empty() {
            "void".to_string()
        } else {
            params.join(", ")
        };
        // A `noreturn` function: the C compiler knows a call never returns.
        let nr = if f.noreturn {
            "__attribute__((noreturn)) "
        } else {
            ""
        };
        if f.export {
            let name = extern_symbol(&f.name);
            return format!(
                "AYE_EXPORT(\"{name}\") {nr}{} {name}({params})",
                c_type(&f.ret)
            );
        }
        format!(
            "AYE_FN {nr}{} {}({params})",
            c_type(&f.ret),
            fn_name(&f.name)
        )
    }

    fn func(&mut self, f: &Func) {
        let sig = self.signature(f);
        let _ = writeln!(self.out, "\n{sig} {{");
        for (id, l) in f.locals.iter().enumerate() {
            if !f.params.contains(&id) && !l.global {
                let s = format!("{} {};", c_type(&l.ty), Self::local_name(f, id));
                self.line(1, &s);
            }
        }
        if self.join {
            self.line(1, "AYE_PANIC_VARS");
            self.joined.set(0);
        }
        self.from = self.trace && self.calls_from(&f.body);
        if self.from {
            self.line(1, "const uint64_t aye_from_ = aye_from;");
        }
        self.line(1, "AYE_STACK_CHECK();");
        self.block(f, &f.body, 1);
        if self.from && c_type(&f.ret) == "void" {
            self.line(1, "aye_from = aye_from_;");
        }
        let joined = self.joined.get();
        // The body of a function that returns nothing may end without a
        // `return`: it must not run into the calls.
        if joined != 0 && c_type(&f.ret) == "void" {
            self.line(1, "return;");
        }
        for (kind, at) in [
            (PANIC_MSG, "AYE_PANIC_AT"),
            (PANIC_INDEX, "AYE_PANIC_INDEX_AT"),
            (PANIC_SLICE, "AYE_PANIC_SLICE_AT"),
        ] {
            if joined & kind != 0 {
                self.line(0, at);
            }
        }
        self.out.push_str("}\n");
    }

    /// The statement that panics at `span` with `msg` (a C string literal).
    fn panic(&self, span: Span, msg: &str) -> String {
        if self.join {
            self.joined.set(self.joined.get() | PANIC_MSG);
            return format!("AYE_PANIC_GO({}, {msg});", line_col(span));
        }
        format!("aye_panic({}, {msg});", line_col(span))
    }

    /// The statement that panics at `span`: index `i` out of `0..n`.
    fn panic_index(&self, span: Span, i: &str, n: &str) -> String {
        if self.join {
            self.joined.set(self.joined.get() | PANIC_INDEX);
            return format!("AYE_PANIC_INDEX_GO({}, {i}, {n});", line_col(span));
        }
        format!("aye_panic_index({}, {i}, {n});", line_col(span))
    }

    /// The statement that panics at `span`: slice `lo..hi` of `n`.
    fn panic_slice(&self, span: Span, lo: &str, hi: &str, n: &str) -> String {
        if self.join {
            self.joined.set(self.joined.get() | PANIC_SLICE);
            return format!("AYE_PANIC_SLICE_GO({}, {lo}, {hi}, {n});", line_col(span));
        }
        format!("aye_panic_slice({}, {lo}, {hi}, {n});", line_col(span))
    }

    fn block(&mut self, f: &Func, b: &Block, ind: usize) {
        for s in b {
            self.stmt(f, s, ind);
        }
    }

    /// Does `b` call a function from outside std?
    fn calls_from(&self, b: &Block) -> bool {
        b.iter().any(|s| match &s.kind {
            StmtKind::Assign(_, rv) | StmtKind::Eval(rv) => is_call(rv) && !self.in_std(s.span),
            StmtKind::If { then, els, .. } => self.calls_from(then) || self.calls_from(els),
            StmtKind::Loop { body, cont } => self.calls_from(body) || self.calls_from(cont),
            StmtKind::Safety { body, .. } => self.calls_from(body),
            _ => false,
        })
    }

    fn in_std(&self, span: Span) -> bool {
        self.files[span.file as usize].starts_with("\"std/")
    }

    fn stmt(&mut self, f: &Func, s: &Stmt, ind: usize) {
        let _ = writeln!(
            self.out,
            "#line {} {}",
            s.span.line, self.files[s.span.file as usize]
        );
        self.last_line = Some((s.span.line, s.span.file as usize, self.out.len()));
        self.at = s.span;
        if self.from {
            match &s.kind {
                StmtKind::Assign(_, rv) | StmtKind::Eval(rv)
                    if is_call(rv) && !self.in_std(s.span) =>
                {
                    let col = (s.span.file as u64) << 16 | s.span.col.min(0xffff) as u64;
                    let at = (s.span.line as u64) << 32 | col;
                    self.line(ind, &format!("aye_from = {at:#x}ull;"));
                }
                StmtKind::Return(_) => self.line(ind, "aye_from = aye_from_;"),
                _ => {}
            }
        }
        match &s.kind {
            StmtKind::Assign(place, rv) => {
                let mut checks = Vec::new();
                self.place_checks(f, place, true, &mut checks);
                self.rvalue_checks(f, rv, &mut checks);
                for c in &checks {
                    self.line(ind, c);
                }
                let p = self.place(f, place);
                let line = match rv {
                    // Overflow is checked as the result is stored.
                    Rvalue::Binary {
                        op: op @ (BinOp::Add | BinOp::Sub | BinOp::Mul),
                        lhs,
                        rhs,
                        ty: Type::Int(_),
                        span,
                    } if self.checks => {
                        let (a, b) = (self.operand(f, lhs), self.operand(f, rhs));
                        format!(
                            "if (AYE_UNLIKELY(__builtin_{}_overflow({a}, {b}, &{p}))) {}",
                            overflow_builtin(*op),
                            self.panic(*span, "\"integer overflow\"")
                        )
                    }
                    _ => format!("{p} = {};", self.rvalue(f, rv)),
                };
                self.line(ind, &line);
            }
            StmtKind::Eval(rv) => {
                let mut checks = Vec::new();
                self.rvalue_checks(f, rv, &mut checks);
                for c in &checks {
                    self.line(ind, c);
                }
                // A value dropped with `_ = x` is cast to `void` (no warning).
                let line = match rv {
                    Rvalue::Use(_) | Rvalue::Load(_) => format!("(void){};", self.rvalue(f, rv)),
                    _ => format!("{};", self.rvalue(f, rv)),
                };
                self.line(ind, &line);
            }
            StmtKind::If { cond, then, els } => {
                let c = self.operand(f, cond);
                match (then.is_empty(), els.is_empty()) {
                    (false, _) => {
                        self.line(ind, &format!("if ({c}) {{"));
                        self.block(f, then, ind + 1);
                        if !els.is_empty() {
                            self.line(ind, "} else {");
                            self.block(f, els, ind + 1);
                        }
                    }
                    (true, false) => {
                        self.line(ind, &format!("if (!{c}) {{"));
                        self.block(f, els, ind + 1);
                    }
                    (true, true) => self.line(ind, "{"),
                }
                self.line(ind, "}");
            }
            StmtKind::Loop { body, cont } => {
                let label = if cont.is_empty() {
                    None
                } else {
                    self.next_label += 1;
                    Some(format!("aye_continue_{}", self.next_label))
                };
                self.line(ind, "for (;;) {");
                self.loops.push(label.clone());
                self.block(f, body, ind + 1);
                self.loops.pop();
                if let Some(l) = label {
                    self.line(ind, &format!("{l}:;"));
                    self.block(f, cont, ind + 1);
                }
                self.line(ind, "}");
            }
            StmtKind::Break => self.line(ind, "break;"),
            StmtKind::Continue => match self.loops.last().cloned().flatten() {
                Some(l) => self.line(ind, &format!("goto {l};")),
                None => self.line(ind, "continue;"),
            },
            StmtKind::Return(None) => self.line(ind, "return;"),
            StmtKind::Return(Some(op)) => {
                let line = format!("return {};", self.operand(f, op));
                self.line(ind, &line);
            }
            StmtKind::TracePush(span) if self.trace => {
                self.line(ind, &format!("aye_trace_push({});", line_col(*span)));
            }
            StmtKind::TraceRestore(t) if self.trace => {
                self.line(
                    ind,
                    &format!("aye_trace_len = {};", Self::local_name(f, *t)),
                );
            }
            StmtKind::TracePush(_) | StmtKind::TraceRestore(_) => {}
            StmtKind::Check {
                cond: Some(c),
                msg,
                span,
            } => {
                if self.checks {
                    let line = format!(
                        "if (AYE_UNLIKELY(!{})) {}",
                        self.operand(f, c),
                        self.panic(*span, &format!("\"{msg}\""))
                    );
                    self.line(ind, &line);
                }
            }
            StmtKind::Safety { on, body } => {
                let saved = self.checks;
                self.checks = *on && self.mode_checks;
                self.block(f, body, ind);
                self.checks = saved;
            }
            StmtKind::Check {
                cond: None,
                msg,
                span,
            } => {
                if self.checks {
                    let line = self.panic(*span, &format!("\"{msg}\""));
                    self.line(ind, &line);
                } else {
                    self.line(ind, "__builtin_unreachable();");
                }
            }
        }
    }

    fn operand(&self, f: &Func, op: &Operand) -> String {
        match op {
            Operand::Local(id) => Self::local_name(f, *id),
            Operand::Int(v, it) => c_int_of(*v, *it),
            Operand::Float(v, ft) => c_float_of(*v, *ft),
            Operand::Bool(b) => b.to_string(),
            Operand::Str(s) => format!("((aye_S_u8){{(uint8_t*){}, {}}})", c_str(s), s.len()),
            Operand::Fn {
                name,
                is_extern: true,
            } => extern_symbol(name).to_string(),
            Operand::Fn {
                name,
                is_extern: false,
            } => fn_name(name),
        }
    }

    /// The place `p` as a C lvalue; its bounds checks are `place_checks`.
    fn place(&self, f: &Func, p: &Place) -> String {
        let mut s = Self::local_name(f, p.local);
        for proj in &p.proj {
            s = self.project(f, s, proj);
        }
        s
    }

    fn project(&self, f: &Func, s: String, proj: &Proj) -> String {
        match proj {
            Proj::Field(name) => format!("{s}.{}", c_field(name)),
            Proj::Index {
                index,
                len: Len::Array(_),
                ..
            } => format!("{s}.a[{}]", self.operand(f, index)),
            Proj::Index {
                index,
                len: Len::Lanes(_),
                ..
            } => format!("{s}[{}]", self.operand(f, index)),
            Proj::Index {
                index,
                len: Len::Slice,
                ..
            } => format!("{s}.ptr[{}]", self.operand(f, index)),
            Proj::Index {
                index,
                len: Len::Unchecked,
                ..
            } => format!("{s}[{}]", self.operand(f, index)),
            Proj::Deref => format!("(*{s})"),
        }
    }

    /// The checks of the place `p`, in order (a later length can be read
    /// through an earlier index): bounds, and in debug mode that the memory
    /// it goes through is not freed. `access`: `p` itself is read or written.
    fn place_checks(&self, f: &Func, p: &Place, access: bool, out: &mut Vec<String>) {
        if !self.checks {
            return;
        }
        let mut s = Self::local_name(f, p.local);
        // Is `s` in memory that a pointer or a slice leads to?
        let mut hop = false;
        let mut at = self.at;
        let fresh = |s: &str, at: Span| format!("AYE_FRESH({s}, {})", line_col(at));
        for proj in &p.proj {
            let through = matches!(
                proj,
                Proj::Deref
                    | Proj::Index {
                        len: Len::Slice | Len::Unchecked,
                        ..
                    }
            );
            let lane = matches!(
                proj,
                Proj::Index {
                    len: Len::Lanes(_),
                    ..
                }
            );
            if hop && (through || lane) && self.trace {
                out.push(fresh(&s, at));
                hop = false;
            }
            hop = hop || through;
            if let Proj::Index { span, .. } = proj {
                at = *span;
            }
            if let Proj::Index {
                index,
                len,
                span,
                checked: true,
            } = proj
            {
                let n = match len {
                    Len::Array(n) | Len::Lanes(n) if matches!(index, Operand::Int(v, _) if (*v as u64) < *n) => {
                        None
                    }
                    Len::Array(n) | Len::Lanes(n) => Some(n.to_string()),
                    Len::Slice => Some(format!("{s}.len")),
                    Len::Unchecked => None,
                };
                if let Some(n) = n {
                    let i = self.operand(f, index);
                    out.push(format!(
                        "if (AYE_UNLIKELY((size_t){i} >= {n})) {}",
                        self.panic_index(*span, &i, &n)
                    ));
                }
            }
            s = self.project(f, s, proj);
        }
        if hop && access && self.trace {
            out.push(fresh(&s, at));
        }
    }

    /// The checks of the rvalue `rv` other than overflow of `+ - *`: its
    /// places' bounds, slice bounds, division by zero, shift amounts,
    /// negation and casts.
    fn rvalue_checks(&self, f: &Func, rv: &Rvalue, out: &mut Vec<String>) {
        if !self.checks {
            return;
        }
        let panic = |cond: String, span: Span, msg: &str| {
            format!(
                "if (AYE_UNLIKELY({cond})) {}",
                self.panic(span, &format!("\"{msg}\""))
            )
        };
        if self.trace {
            self.handed_checks(f, rv, out);
        }
        match rv {
            Rvalue::Load(p) | Rvalue::IsSome { place: p, .. } | Rvalue::IsErr(p) => {
                self.place_checks(f, p, true, out)
            }
            Rvalue::AddrOf(p) => self.place_checks(f, p, false, out),
            Rvalue::Slice {
                base,
                len,
                lo,
                hi,
                span,
                checked,
                ..
            } => {
                let access = matches!(len, Len::Slice | Len::Unchecked);
                self.place_checks(f, base, access, out);
                if !checked {
                    return;
                }
                let b = self.place(f, base);
                let n = match len {
                    Len::Array(n) | Len::Lanes(n) => n.to_string(),
                    Len::Slice => format!("{b}.len"),
                    // No length: only `lo <= hi` is checked.
                    Len::Unchecked => self.operand(f, hi.as_ref().unwrap()),
                };
                let lo = self.operand(f, lo);
                let hi = hi
                    .as_ref()
                    .map(|h| self.operand(f, h))
                    .unwrap_or_else(|| n.clone());
                out.push(format!(
                    "if (AYE_UNLIKELY((size_t){lo} > (size_t){hi} || (size_t){hi} > {n})) {}",
                    self.panic_slice(*span, &lo, &hi, &n)
                ));
            }
            // A constant divisor other than 0 and -1 needs no check.
            Rvalue::Binary {
                op: BinOp::Div | BinOp::Rem,
                lhs,
                rhs,
                ty: Type::Int(it),
                span,
            } => {
                if matches!(rhs, Operand::Int(v, _) if *v != 0 && *v != -1) {
                    return;
                }
                let (a, b) = (self.operand(f, lhs), self.operand(f, rhs));
                out.push(panic(format!("{b} == 0"), *span, "division by zero"));
                if it.signed() {
                    out.push(panic(
                        format!("{a} == {} && {b} == -1", c_int_of(it.min(self.layout), *it)),
                        *span,
                        "integer overflow",
                    ));
                }
            }
            Rvalue::Binary {
                op: BinOp::Shl | BinOp::Shr,
                rhs,
                ty: Type::Int(it),
                span,
                ..
            } => {
                if !matches!(rhs, Operand::Int(v, _) if *v >= 0 && *v < it.bits(self.layout) as i128)
                {
                    let cond = format!(
                        "(uint64_t){} >= {}",
                        self.operand(f, rhs),
                        it.bits(self.layout)
                    );
                    out.push(panic(cond, *span, "shift amount out of range"));
                }
            }
            Rvalue::Neg {
                val,
                ty: Type::Int(it),
                span,
            } if it.signed() => {
                out.push(panic(
                    format!(
                        "{} == {}",
                        self.operand(f, val),
                        c_int_of(it.min(self.layout), *it)
                    ),
                    *span,
                    "integer overflow",
                ));
            }
            Rvalue::Cast {
                val,
                from,
                to,
                span,
            } => {
                let v = self.operand(f, val);
                match (from, to) {
                    (Type::Int(fi), Type::Int(ti)) => {
                        let mut conds = Vec::new();
                        let l = self.layout;
                        if fi.min(l) < ti.min(l) {
                            conds.push(format!("(int64_t){v} < {}", c_int(ti.min(l))));
                        }
                        if fi.max(l) > ti.max(l) {
                            let cast = if fi.signed() { "int64_t" } else { "uint64_t" };
                            conds.push(format!("({cast}){v} > {}", c_int(ti.max(l))));
                        }
                        if !conds.is_empty() {
                            out.push(panic(
                                conds.join(" || "),
                                *span,
                                "integer cast out of range",
                            ));
                        }
                    }
                    (Type::Float(_), Type::Int(ti)) => {
                        let cond = format!("!({})", float_fits_c(&v, *ti, self.layout));
                        out.push(panic(cond, *span, "float to integer cast out of range"));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Debug mode: the checks that memory which `rv` hands to C or to the
    /// runtime is not freed. An `extern fn` gets a pointer without its
    /// length; one with a length of 0 among its arguments (a `usize` or a
    /// `u64`) is taken to use no memory.
    fn handed_checks(&self, f: &Func, rv: &Rvalue, out: &mut Vec<String>) {
        let at = line_col(self.at);
        let mut check = |ptr: &str, n: &str| out.push(format!("AYE_FRESH_N({ptr}, {n}, {at})"));
        let mut slice = |op: &Operand, ty: &Type| {
            if matches!((op, ty), (Operand::Local(_), Type::Slice(..))) {
                let v = self.operand(f, op);
                check(&format!("({v}).ptr"), &format!("({v}).len"));
            }
        };
        match rv {
            Rvalue::Print {
                arg: Some((op, ty)),
                ..
            } => slice(op, ty),
            Rvalue::Log { args, .. }
            | Rvalue::Intrinsic {
                op: Intrinsic::ExpectEqual,
                args,
                ..
            } => args.iter().for_each(|(op, ty)| slice(op, ty)),
            Rvalue::Intrinsic {
                op:
                    Intrinsic::AtomicLoad
                    | Intrinsic::AtomicStore
                    | Intrinsic::AtomicAdd
                    | Intrinsic::AtomicSub
                    | Intrinsic::AtomicCas
                    | Intrinsic::GeneralDeinit
                    | Intrinsic::ArenaDeinit
                    | Intrinsic::ArenaReset,
                args,
                ..
            } => check(&self.operand(f, &args[0].0), "1"),
            Rvalue::Call {
                is_extern: true,
                args,
                ..
            } => {
                let is_len = |t: &Type| matches!(t, Type::Int(IntTy::Usize | IntTy::U64));
                let (mut ptrs, mut lens) = (Vec::new(), Vec::new());
                for a in args {
                    match a {
                        Operand::Local(id) => match &f.locals[*id].ty {
                            Type::Ptr(..) | Type::CPtr(_) => ptrs.push(self.operand(f, a)),
                            t if is_ptr_optional(t) => ptrs.push(self.operand(f, a)),
                            t if is_len(t) => lens.push(self.operand(f, a)),
                            _ => {}
                        },
                        Operand::Int(0, IntTy::Usize | IntTy::U64) => return,
                        _ => {}
                    }
                }
                let n = if lens.is_empty() {
                    "1".to_string()
                } else {
                    lens.join(" && ")
                };
                ptrs.iter().for_each(|p| check(p, &n));
            }
            _ => {}
        }
    }

    fn rvalue(&self, f: &Func, rv: &Rvalue) -> String {
        match rv {
            Rvalue::Use(op) => self.operand(f, op),
            Rvalue::Load(p) => self.place(f, p),
            // Integer arithmetic wraps (`-fwrapv`): the checks come before
            // the statement, and overflow of `+ - *` is checked as the
            // result is stored (a statement expression elsewhere).
            Rvalue::Binary {
                op,
                lhs,
                rhs,
                ty,
                span,
            } => {
                let (a, b) = (self.operand(f, lhs), self.operand(f, rhs));
                match (op, ty) {
                    (BinOp::Add | BinOp::Sub | BinOp::Mul, Type::Int(it)) if self.checks => {
                        format!(
                            "({{ {} r_; if (AYE_UNLIKELY(__builtin_{}_overflow({a}, {b}, &r_))) {} r_; }})",
                            int_c(*it),
                            overflow_builtin(*op),
                            self.panic(*span, "\"integer overflow\"")
                        )
                    }
                    (BinOp::Add | BinOp::AddWrap, Type::Int(it)) => {
                        format!("(({})({a} + {b}))", int_c(*it))
                    }
                    (BinOp::Sub | BinOp::SubWrap, Type::Int(it)) => {
                        format!("(({})({a} - {b}))", int_c(*it))
                    }
                    (BinOp::Mul | BinOp::MulWrap, Type::Int(it)) => {
                        format!("(({})({a} * {b}))", int_c(*it))
                    }
                    (BinOp::Div | BinOp::Rem, Type::Int(it)) => {
                        format!("(({})({a} {} {b}))", int_c(*it), op.as_str())
                    }
                    // The amount is masked: a left shift drops the bits
                    // shifted out, and `>>` of a signed value is arithmetic.
                    (BinOp::Shl, Type::Int(it)) => {
                        let ut = uint_c(*it, self.layout);
                        format!(
                            "(({})(({ut}){a} << (({ut}){b} & {}u)))",
                            int_c(*it),
                            it.bits(self.layout) - 1
                        )
                    }
                    (BinOp::Shr, Type::Int(it)) => {
                        format!(
                            "(({})({a} >> (({}){b} & {}u)))",
                            int_c(*it),
                            uint_c(*it, self.layout),
                            it.bits(self.layout) - 1
                        )
                    }
                    (BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor, _) => {
                        format!("(({})({a} {} {b}))", c_type(ty), op.as_str())
                    }
                    // Enums without payloads compare by tag.
                    (_, Type::Enum(_)) => format!("({a}.tag {} {b}.tag)", op.as_str()),
                    // A lane comparison gives -1 or 0 per lane, as a mask.
                    (
                        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge,
                        Type::Simd(_, n),
                    ) => {
                        format!(
                            "__builtin_convertvector(({a} {} {b}), {})",
                            op.as_str(),
                            c_type(&Type::Simd(Box::new(Type::Bool), *n))
                        )
                    }
                    _ => format!("({a} {} {b})", op.as_str()),
                }
            }
            Rvalue::Neg { val, ty, .. } => {
                let v = self.operand(f, val);
                match ty {
                    Type::Int(it) => format!("(({})-{v})", int_c(*it)),
                    _ => format!("(-{v})"),
                }
            }
            Rvalue::Not(op) => format!("(!{})", self.operand(f, op)),
            Rvalue::BitNot { val, ty } => format!("(({})~{})", c_type(ty), self.operand(f, val)),
            Rvalue::InRanges { val, ranges, ty } => {
                let v = self.operand(f, val);
                let tests: Vec<String> = ranges
                    .iter()
                    .map(|&(lo, hi)| {
                        let (l, h) = (c_int_of(lo, *ty), c_int_of(hi, *ty));
                        match (
                            lo == hi,
                            lo == ty.min(self.layout),
                            hi == ty.max(self.layout),
                        ) {
                            (true, ..) => format!("{v} == {l}"),
                            (_, true, true) => "1".to_string(),
                            (_, true, _) => format!("{v} <= {h}"),
                            (_, _, true) => format!("{v} >= {l}"),
                            _ => format!("({v} >= {l} && {v} <= {h})"),
                        }
                    })
                    .collect();
                format!("({})", tests.join(" || "))
            }
            Rvalue::Cast { val, to, .. } => format!("(({}){})", c_type(to), self.operand(f, val)),
            Rvalue::Call {
                name,
                is_extern,
                args,
            } => {
                let args: Vec<String> = args.iter().map(|a| self.operand(f, a)).collect();
                let name = if *is_extern {
                    extern_symbol(name).to_string()
                } else {
                    fn_name(name)
                };
                format!("{name}({})", args.join(", "))
            }
            Rvalue::CallValue { callee, args } => {
                let args: Vec<String> = args.iter().map(|a| self.operand(f, a)).collect();
                format!("{}({})", self.operand(f, callee), args.join(", "))
            }
            Rvalue::SizeOf(t) => format!("((size_t)sizeof({}))", c_type(t)),
            // A struct is zeroed by bytes, so its padding is zero too.
            Rvalue::Zeroed(t) if is_composite(t) => {
                format!(
                    "({{ {} z_; __builtin_memset(&z_, 0, sizeof z_); z_; }})",
                    c_type(t)
                )
            }
            Rvalue::Zeroed(t) => format!("(({})0)", c_type(t)),
            Rvalue::PtrCast { val, ty } => format!("(({}){})", c_type(ty), self.operand(f, val)),
            Rvalue::DynCall { recv, method, args } => {
                let r = self.operand(f, recv);
                let args: String = args
                    .iter()
                    .map(|a| format!(", {}", self.operand(f, a)))
                    .collect();
                format!("{r}.vt->{}({r}.ptr{args})", c_field(method))
            }
            Rvalue::Downcast {
                val,
                iface,
                strukt,
                ty,
            } => {
                let d = self.operand(f, val);
                format!(
                    "({d}.vt == &{} ? ({}){d}.ptr : NULL)",
                    vtable_name(iface, strukt),
                    c_type(ty)
                )
            }
            Rvalue::ToDyn { ptr, iface, strukt } => {
                format!(
                    "((aye_D_{}){{(void *){}, &{}}})",
                    c_name(iface),
                    self.operand(f, ptr),
                    vtable_name(iface, strukt)
                )
            }
            Rvalue::ToAllocator { ptr, strukt } => {
                format!(
                    "((aye_Allocator){{(void *){}, &aye_at_vt_{}}})",
                    self.operand(f, ptr),
                    c_name(strukt)
                )
            }
            Rvalue::Alloc { alloc, ty, span } => {
                let t = c_type(ty);
                format!(
                    "(({t} *)aye_alloc({}, sizeof({t}), _Alignof({t}), {}))",
                    self.operand(f, alloc),
                    line_col(*span)
                )
            }
            // A statement expression: allocate, then fill every element.
            // `resize` (with `old`) copies the old elements first and frees
            // the old slice.
            Rvalue::AllocSlice {
                alloc,
                value,
                elem,
                len,
                old,
                span,
            } => {
                let (t, v, a, lc) = (
                    c_type(elem),
                    self.operand(f, value),
                    self.operand(f, alloc),
                    line_col(*span),
                );
                let opt = c_type(&Type::Optional(Box::new(Type::Slice(
                    Box::new(elem.clone()),
                    true,
                ))));
                let (copy, free) = match old {
                    Some(o) => (
                        format!(
                            "__typeof__({0}) o_ = {0}; for (; i_ < n_ && i_ < o_.len; i_++) p_[i_] = o_.ptr[i_]; ",
                            self.operand(f, o)
                        ),
                        format!("aye_free_n({a}, (void *)o_.ptr, o_.len, sizeof({t}), {lc}); "),
                    ),
                    None => (String::new(), String::new()),
                };
                format!(
                    "({{ {opt} r_ = {{0}}; size_t n_ = (size_t){}; {t} *p_ = n_ ? ({t} *)aye_alloc_n({a}, n_, sizeof({t}), _Alignof({t}), {lc}) : 0; \
                     if (p_ || !n_) {{ size_t i_ = 0; {copy}for (; i_ < n_; i_++) p_[i_] = {v}; {free}r_.has = 1; r_.val.ptr = p_; r_.val.len = n_; }} r_; }})",
                    self.operand(f, len),
                )
            }
            Rvalue::EmptySlice(ty) => format!("(({}){{0, 0}})", c_type(ty)),
            Rvalue::Intrinsic { op, args, span } => self.intrinsic(f, *op, args, *span),
            Rvalue::Print { arg: None, .. } => "aye_rt_printf(\"\\n\")".to_string(),
            Rvalue::Print {
                arg: Some((Operand::Str(s), _)),
                newline,
            } => {
                format!(
                    "aye_print_s((const uint8_t*){}, {}, {newline})",
                    c_str(s),
                    s.len()
                )
            }
            Rvalue::Print {
                arg: Some((op, ty)),
                newline,
            } => {
                let v = self.operand(f, op);
                match ty {
                    Type::Int(it) if it.signed() => format!("aye_print_i({v}, {newline})"),
                    Type::Int(_) => format!("aye_print_u({v}, {newline})"),
                    Type::Float(_) => format!("aye_print_f({v}, {newline})"),
                    Type::Bool => format!("aye_print_b({v}, {newline})"),
                    _ => format!("aye_print_s(({v}).ptr, ({v}).len, {newline})"),
                }
            }
            // A statement expression: flush stdout, then write the prefix
            // (none for `std.log.line`), each piece and argument, and a
            // newline to stderr.
            Rvalue::Log {
                prefix,
                pieces,
                args,
            } => {
                let mut s = String::from("({ aye_rt_fflush(0);");
                match prefix {
                    LogPrefix::Err => s.push_str(" aye_rt_dprintf(2, \"error: \");"),
                    LogPrefix::Info => s.push_str(" aye_rt_dprintf(2, \"info: \");"),
                    LogPrefix::None => {}
                }
                for (i, piece) in pieces.iter().enumerate() {
                    if !piece.is_empty() {
                        let _ = write!(
                            s,
                            " aye_log_s((const uint8_t*){}, {});",
                            c_str(piece),
                            piece.len()
                        );
                    }
                    let Some((op, ty)) = args.get(i) else {
                        continue;
                    };
                    let v = self.operand(f, op);
                    let _ = match ty {
                        Type::Int(it) if it.signed() => write!(s, " aye_log_i({v});"),
                        Type::Int(_) => write!(s, " aye_log_u({v});"),
                        Type::Float(_) => write!(s, " aye_log_f({v});"),
                        Type::Bool => write!(s, " aye_log_b({v});"),
                        Type::ErrorSet(_) => write!(s, " aye_log_e({v});"),
                        _ => write!(s, " aye_log_s(({v}).ptr, ({v}).len);"),
                    };
                }
                s.push_str(" aye_rt_dprintf(2, \"\\n\"); })");
                s
            }
            Rvalue::StructLit { name, fields } => {
                let fs: Vec<String> = fields.iter().map(|o| self.operand(f, o)).collect();
                format!(
                    "(({}){{{}}})",
                    c_type(&Type::Struct(name.clone())),
                    fs.join(", ")
                )
            }
            Rvalue::UnionLit { name, field, val } => {
                format!(
                    "(({}){{.{} = {}}})",
                    c_type(&Type::Struct(name.clone())),
                    c_field(field),
                    self.operand(f, val)
                )
            }
            Rvalue::Variant {
                enum_name,
                tag,
                variant,
                fields,
            } => {
                let t = c_type(&Type::Enum(enum_name.clone()));
                if fields.is_empty() {
                    return format!("(({t}){{.tag = {tag}}})");
                }
                let fs: Vec<String> = fields.iter().map(|o| self.operand(f, o)).collect();
                format!(
                    "(({t}){{.tag = {tag}, .u.{} = {{{}}}}})",
                    c_field(variant),
                    fs.join(", ")
                )
            }
            Rvalue::AddrOf(p) => format!("(&{})", self.place(f, p)),
            Rvalue::Some { val, ty } => {
                let v = self.operand(f, val);
                if is_ptr_optional(ty) {
                    v
                } else {
                    format!("(({}){{.val = {v}, .has = true}})", c_type(ty))
                }
            }
            Rvalue::Null(ty) => {
                if is_ptr_optional(ty) {
                    format!("(({})0)", c_type(ty))
                } else {
                    format!("(({}){{0}})", c_type(ty))
                }
            }
            Rvalue::IsSome { place, ty } => {
                let p = self.place(f, place);
                if is_ptr_optional(ty) {
                    format!("({p} != 0)")
                } else {
                    format!("{p}.has")
                }
            }
            Rvalue::ArrayRepeat {
                ty: ty @ Type::Simd(_, n),
                val,
            } => {
                let v = self.operand(f, val);
                format!("(({}){{{}}})", c_type(ty), vec![v; *n as usize].join(", "))
            }
            Rvalue::ArrayLit {
                ty: ty @ Type::Simd(..),
                elems,
            } => {
                let es: Vec<String> = elems.iter().map(|o| self.operand(f, o)).collect();
                format!("(({}){{{}}})", c_type(ty), es.join(", "))
            }
            Rvalue::ArrayRepeat { ty, val } => {
                let Type::Array(_, n) = ty else {
                    unreachable!()
                };
                let t = c_type(ty);
                format!(
                    "({{ {t} r_; for (size_t i_ = 0; i_ < {n}; i_++) r_.a[i_] = {}; r_; }})",
                    self.operand(f, val)
                )
            }
            Rvalue::ArrayLit { ty, elems } => {
                let es: Vec<String> = elems.iter().map(|o| self.operand(f, o)).collect();
                format!("(({}){{{{{}}}}})", c_type(ty), es.join(", "))
            }
            Rvalue::IsErr(p) => format!("({}.err != 0)", self.place(f, p)),
            Rvalue::Ok { val: None, ty } => format!("(({}){{0}})", c_type(ty)),
            Rvalue::Ok { val: Some(v), ty } => {
                format!("(({}){{.val = {}}})", c_type(ty), self.operand(f, v))
            }
            Rvalue::Err { err, ty } => {
                format!("(({}){{.err = {}}})", c_type(ty), self.operand(f, err))
            }
            Rvalue::TraceLen => if self.trace { "aye_trace_len" } else { "0" }.to_string(),
            Rvalue::Slice {
                base,
                len,
                elem,
                lo,
                hi,
                ..
            } => {
                let b = self.place(f, base);
                let (ptr, n) = match len {
                    Len::Array(n) | Len::Lanes(n) => (format!("{b}.a"), n.to_string()),
                    Len::Slice => (format!("{b}.ptr"), format!("{b}.len")),
                    Len::Unchecked => (b.clone(), self.operand(f, hi.as_ref().unwrap())),
                };
                let lo = self.operand(f, lo);
                let hi = hi.as_ref().map(|h| self.operand(f, h)).unwrap_or(n);
                format!(
                    "(({}){{{ptr} + (size_t){lo}, (size_t){hi} - (size_t){lo}}})",
                    c_type(&Type::Slice(Box::new(elem.clone()), false))
                )
            }
        }
    }

    fn intrinsic(&self, f: &Func, op: Intrinsic, args: &[(Operand, Type)], span: Span) -> String {
        let a: Vec<String> = args.iter().map(|(o, _)| self.operand(f, o)).collect();
        let lc = line_col(span);
        match op {
            Intrinsic::GeneralInit => "aye_general_init()".into(),
            Intrinsic::GeneralAllocator => format!("aye_general_allocator({})", a[0]),
            Intrinsic::GeneralDeinit => format!("aye_general_deinit({})", a[0]),
            Intrinsic::ArenaInit => format!("aye_arena_init({})", a[0]),
            Intrinsic::ArenaAllocator => format!("aye_arena_allocator({})", a[0]),
            Intrinsic::ArenaDeinit => format!("aye_arena_deinit({}, {lc})", a[0]),
            Intrinsic::ArenaReset => format!("aye_arena_reset({}, {lc})", a[0]),
            Intrinsic::Destroy => {
                format!("aye_free({0}, (void *){1}, sizeof(*{1}), {lc})", a[0], a[1])
            }
            Intrinsic::Free => format!(
                "aye_free_n({0}, (void *)({1}).ptr, ({1}).len, sizeof(*({1}).ptr), {lc})",
                a[0], a[1]
            ),
            Intrinsic::TestAllocator => "aye_test_allocator()".into(),
            Intrinsic::Expect => format!("aye_expect({}, {lc})", a[0]),
            Intrinsic::ExpectEqual => match &args[0].1 {
                Type::Int(it) if it.signed() => {
                    format!("aye_expect_eq_i({}, {}, {lc})", a[0], a[1])
                }
                Type::Int(_) => format!("aye_expect_eq_u({}, {}, {lc})", a[0], a[1]),
                Type::Float(_) => format!("aye_expect_eq_f({}, {}, {lc})", a[0], a[1]),
                Type::Bool => format!("aye_expect_eq_b({}, {}, {lc})", a[0], a[1]),
                _ => format!(
                    "aye_expect_eq_s(({0}).ptr, ({0}).len, ({1}).ptr, ({1}).len, {lc})",
                    a[0], a[1]
                ),
            },
            Intrinsic::Hash => unreachable!("lowered to HashMix"),
            // A loop over the lanes: clang vectorizes it at `-O2`.
            Intrinsic::ReduceAdd | Intrinsic::ReduceMin | Intrinsic::ReduceMax => {
                let Type::Simd(e, n) = &args[0].1 else {
                    unreachable!()
                };
                let step = match op {
                    Intrinsic::ReduceAdd => "r_ = r_ + v_[i_]",
                    Intrinsic::ReduceMin => "r_ = v_[i_] < r_ ? v_[i_] : r_",
                    _ => "r_ = v_[i_] > r_ ? v_[i_] : r_",
                };
                format!(
                    "({{ {} v_ = {}; {} r_ = v_[0]; for (int i_ = 1; i_ < {n}; i_++) {step}; r_; }})",
                    c_type(&args[0].1),
                    a[0],
                    c_type(e)
                )
            }
            Intrinsic::All | Intrinsic::Any => {
                let Type::Simd(_, n) = &args[0].1 else {
                    unreachable!()
                };
                let (init, step) = if op == Intrinsic::All {
                    ("1", "r_ = r_ && v_[i_]")
                } else {
                    ("0", "r_ = r_ || v_[i_]")
                };
                format!(
                    "({{ {} v_ = {}; bool r_ = {init}; for (int i_ = 0; i_ < {n}; i_++) {step}; r_; }})",
                    c_type(&args[0].1),
                    a[0]
                )
            }
            Intrinsic::Select => {
                let Type::Simd(_, n) = &args[1].1 else {
                    unreachable!()
                };
                let t = c_type(&args[1].1);
                format!(
                    "({{ {} m_ = {}; {t} a_ = {}, b_ = {}, r_; for (int i_ = 0; i_ < {n}; i_++) r_[i_] = m_[i_] ? a_[i_] : b_[i_]; r_; }})",
                    c_type(&args[0].1),
                    a[0],
                    a[1],
                    a[2]
                )
            }
            Intrinsic::TagName => match &args[0].1 {
                Type::Enum(n) => {
                    let names = &self.enum_names.iter().find(|(e, _)| e == n).unwrap().1;
                    let table: Vec<String> = names
                        .iter()
                        .map(|v| format!("{{(uint8_t*){}, {}}}", c_str(v.as_bytes()), v.len()))
                        .collect();
                    format!(
                        "({{ static const aye_S_u8 n_[] = {{{}}}; n_[({}).tag]; }})",
                        table.join(", "),
                        a[0]
                    )
                }
                _ => format!(
                    "({{ const char *n_ = aye_error_names[{}]; (aye_S_u8){{(uint8_t*)n_, __builtin_strlen(n_)}}; }})",
                    a[0]
                ),
            },
            Intrinsic::HashMix => {
                let bits = match &args[1].1 {
                    Type::Float(_) => format!("aye_hash_f64({})", a[1]),
                    Type::Enum(_) => format!("(uint64_t)({}).tag", a[1]),
                    Type::Int(_) | Type::Bool | Type::ErrorSet(_) => format!("(uint64_t){}", a[1]),
                    _ => format!("(uint64_t)(uintptr_t){}", a[1]),
                };
                format!("aye_hash_mix({}, {bits})", a[0])
            }
            Intrinsic::AtomicLoad => format!("__atomic_load_n({}, __ATOMIC_SEQ_CST)", a[0]),
            Intrinsic::AtomicStore => {
                format!("__atomic_store_n({}, {}, __ATOMIC_SEQ_CST)", a[0], a[1])
            }
            Intrinsic::AtomicAdd => {
                format!("__atomic_fetch_add({}, {}, __ATOMIC_SEQ_CST)", a[0], a[1])
            }
            Intrinsic::AtomicSub => {
                format!("__atomic_fetch_sub({}, {}, __ATOMIC_SEQ_CST)", a[0], a[1])
            }
            Intrinsic::AtomicCas => format!(
                "({{ {} aye_expected = {}; __atomic_compare_exchange_n({}, &aye_expected, {}, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST); }})",
                c_type(&args[1].1),
                a[1],
                a[0],
                a[2]
            ),
        }
    }
}

/// The C initializer of a global of type `ty` with the value `v`.
fn const_init(p: &Program, v: &ConstVal, ty: &Type) -> String {
    let list = |vals: &[ConstVal], tys: &[&Type]| -> String {
        vals.iter()
            .zip(tys)
            .map(|(v, t)| const_init(p, v, t))
            .collect::<Vec<_>>()
            .join(", ")
    };
    match (v, ty) {
        (ConstVal::Int(n), Type::Int(it)) => c_int_of(*n, *it),
        (ConstVal::Float(x), Type::Float(ft)) => c_float_of(*x, *ft),
        (ConstVal::Bool(b), _) => b.to_string(),
        (ConstVal::Str(s), _) => format!("{{(uint8_t*){}, {}}}", c_str(s), s.len()),
        (ConstVal::EmptySlice, _) => "{0, 0}".to_string(),
        (ConstVal::Error(e), _) => e.to_string(),
        (ConstVal::Fn(name, true), _) => extern_symbol(name).to_string(),
        (ConstVal::Fn(name, false), _) => fn_name(name),
        (ConstVal::Null, t) if is_ptr_optional(t) => "0".to_string(),
        (ConstVal::Null, _) | (ConstVal::Zeroed, _) => "{0}".to_string(),
        (ConstVal::Some(x), Type::Optional(inner)) => {
            format!("{{.val = {}, .has = true}}", const_init(p, x, inner))
        }
        (ConstVal::Agg(elems), Type::Array(el, _)) => {
            format!("{{{{{}}}}}", list(elems, &vec![&**el; elems.len()]))
        }
        (ConstVal::Agg(elems), Type::Simd(el, _)) => {
            format!("{{{}}}", list(elems, &vec![&**el; elems.len()]))
        }
        (ConstVal::Agg(fields), Type::Struct(name)) => {
            let def = p.structs.iter().find(|s| s.name == *name).unwrap();
            format!(
                "{{{}}}",
                list(
                    fields,
                    &def.fields.iter().map(|(_, t)| t).collect::<Vec<_>>()
                )
            )
        }
        (ConstVal::Union(i, x), Type::Struct(name)) => {
            let (f, t) = &p.structs.iter().find(|s| s.name == *name).unwrap().fields[*i];
            format!("{{.{} = {}}}", c_field(f), const_init(p, x, t))
        }
        (ConstVal::Variant(tag, fields), Type::Enum(name)) => {
            let v = &p.enums.iter().find(|e| e.name == *name).unwrap().variants[*tag];
            if fields.is_empty() {
                return format!("{{.tag = {tag}}}");
            }
            let tys: Vec<&Type> = v.fields.iter().map(|(_, t)| t).collect();
            format!(
                "{{.tag = {tag}, .u.{} = {{{}}}}}",
                c_field(&v.name),
                list(fields, &tys)
            )
        }
        _ => unreachable!("constant {v:?} of type {ty}"),
    }
}

/// The types of `@sizeOf` in `b`: no value of them may exist.
fn sizeof_types(b: &Block, out: &mut Vec<Type>) {
    for s in b {
        match &s.kind {
            StmtKind::Assign(_, Rvalue::SizeOf(t)) | StmtKind::Eval(Rvalue::SizeOf(t)) => {
                out.push(t.clone())
            }
            StmtKind::If {
                then: a, els: b, ..
            }
            | StmtKind::Loop { body: a, cont: b } => {
                sizeof_types(a, out);
                sizeof_types(b, out);
            }
            StmtKind::Safety { body, .. } => sizeof_types(body, out),
            _ => {}
        }
    }
}

fn collect_type(t: &Type, seen: &mut HashSet<Type>, all: &mut Vec<Type>) {
    if !seen.insert(t.clone()) {
        return;
    }
    match t {
        Type::Array(e, _)
        | Type::Simd(e, _)
        | Type::Slice(e, _)
        | Type::CPtr(e)
        | Type::Ptr(e, _)
        | Type::Optional(e)
        | Type::ErrorUnion(_, e) => collect_type(e, seen, all),
        Type::Fn(params, ret) => {
            for t in params.iter().chain([&**ret]) {
                collect_type(t, seen, all);
            }
        }
        _ => {}
    }
    all.push(t.clone());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 200 one-line functions and one big one, as `emit` lays them out.
    fn program() -> (String, Parts) {
        let mut c = String::from("#include <stdint.h>\n");
        for i in 0..=200 {
            c.push_str(&format!("AYE_FN int f{i}(void);\n"));
        }
        let mut parts = Parts::default();
        for i in 0..=200 {
            parts
                .funcs
                .push((c.len(), format!("#line {i} \"a.aye\"\n")));
            let body = if i == 200 {
                "    f0();\n".repeat(100)
            } else {
                String::new()
            };
            c.push_str(&format!(
                "\nAYE_FN int f{i}(void) {{\n{body}    return {i};\n}}\n"
            ));
        }
        parts.tail = (c.len(), String::new());
        c.push_str("\nint main(void) { return f200(); }\n");
        (c, parts)
    }

    #[test]
    fn split_defines_small_functions_inline_in_the_header() {
        let (c, parts) = program();
        let (h, units) = parts.split(&c, "p.h", 4, 100).unwrap();
        assert!(h.contains("\nstatic inline int f0(void);\n"));
        assert!(
            h.contains("#line 0 \"a.aye\"\n\nstatic inline int f0(void) {\n    return 0;\n}\n")
        );
        assert!(h.contains("\nAYE_FN int f200(void);\n"));
        assert_eq!(units.len(), 1);
        assert!(units[0].contains("\nAYE_FN int f200(void) {\n"));
        assert!(!units.iter().any(|u| u.contains("int f0(void) {")));
    }

    #[test]
    fn split_without_small_keeps_every_function_in_a_unit() {
        let (c, parts) = program();
        let (h, units) = parts.split(&c, "p.h", 4, 0).unwrap();
        assert_eq!(h, c[..parts.funcs[0].0]);
        assert!(!units.concat().contains("static inline"));
        assert_eq!(units.len(), 4);
    }
}

/// `x as T` of a float `x`: constant evaluation (`IntTy::float_fits`) and the
/// run-time check that `float_fits_c` emits agree on every edge, from `f64`
/// and from `f32`.
#[cfg(test)]
mod float_to_int_tests {
    use super::*;
    use FloatTy::{F32, F64};
    use IntTy::*;

    const P63: f64 = 9223372036854775808.0;
    const P64: f64 = 18446744073709551616.0;

    /// (target, source type, value, converts). An `f32` value is exact in
    /// `f32`: the next one below 2^31 is 2^31 - 128, below 2^63 it is
    /// 2^63 - 2^39; `2^31 - 1` is not an `f32` (it rounds to 2^31).
    fn table() -> Vec<(IntTy, FloatTy, f64, bool)> {
        let mut t = vec![
            (I64, F64, -P63, true),
            (I64, F64, -P63 - 2048.0, false),
            (I64, F64, P63, false),
            (I64, F64, P63 - 1024.0, true),
            (I64, F32, -P63, true),
            (I64, F32, -P63 - 2f64.powi(40), false),
            (I64, F32, P63, false),
            (I64, F32, P63 - 2f64.powi(39), true),
            (I32, F64, -2147483648.0, true),
            (I32, F64, -2147483648.9, true),
            (I32, F64, -2147483649.0, false),
            (I32, F64, 2147483647.9, true),
            (I32, F64, 2147483648.0, false),
            (I32, F32, -2147483648.0, true),
            (I32, F32, -2147483904.0, false),
            (I32, F32, 2147483520.0, true),
            (I32, F32, 2147483648.0, false),
            (U64, F64, P64, false),
            (U64, F64, P64 - 2048.0, true),
            (U64, F32, P64, false),
            (U64, F32, P64 - 2f64.powi(40), true),
            (U32, F64, 4294967295.9, true),
            (U32, F64, 4294967296.0, false),
            (U32, F32, 4294967040.0, true),
            (U32, F32, 4294967296.0, false),
            (U8, F64, -0.5, true),
            (U8, F64, -0.9999, true),
            (U8, F64, 255.9, true),
            (U8, F64, 256.0, false),
            (U32, F64, -0.9999, true),
            (Isize, F64, -P63, true),
            (Isize, F64, -P63 - 2048.0, false),
            (Usize, F64, P64, false),
        ];
        // The small widths at their edges, from both sources (all exact in `f32`).
        for (it, lo, hi) in [
            (I8, -128.0, 127.0),
            (I16, -32768.0, 32767.0),
            (U8, 0.0, 255.0),
            (U16, 0.0, 65535.0),
            (U32, 0.0, 0.0),
            (U64, 0.0, 0.0),
        ] {
            for ft in [F64, F32] {
                t.push((it, ft, lo - 0.5, true));
                t.push((it, ft, lo - 1.0, false));
                if hi > 0.0 {
                    t.push((it, ft, hi + 0.5, true));
                    t.push((it, ft, hi + 1.0, false));
                }
            }
        }
        for it in [I8, I16, I32, I64, U8, U16, U32, U64] {
            for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                t.push((it, F64, x, false));
                t.push((it, F32, x, false));
            }
        }
        t
    }

    fn c_lit(x: f64) -> String {
        if x.is_nan() {
            "NAN".into()
        } else if x.is_infinite() {
            (if x > 0.0 { "INFINITY" } else { "-INFINITY" }).into()
        } else {
            c_float(x)
        }
    }

    #[test]
    fn constant_evaluation_follows_the_table() {
        for (it, ft, x, ok) in table() {
            if ft == F32 && !x.is_nan() {
                assert_eq!(x as f32 as f64, x, "{x} is not an f32");
            }
            assert_eq!(it.float_fits(Layout::LP64, x), ok, "{x} as {}", it.name());
        }
    }

    /// The emitted check, compiled with clang and run: the same answers.
    #[test]
    fn the_run_time_check_agrees_with_constant_evaluation() {
        let t = table();
        let mut c = String::from("#include <math.h>\n#include <stdio.h>\nint main(void) {\n");
        for (i, (it, ft, x, _)) in t.iter().enumerate() {
            let (cty, v) = match ft {
                F64 => ("double", c_lit(*x)),
                F32 => ("float", format!("(float){}", c_lit(*x))),
            };
            c.push_str(&format!(
                "    {{ volatile {cty} v{i} = {v}; {cty} x = v{i}; putchar(({}) ? '1' : '0'); }}\n",
                float_fits_c("x", *it, Layout::LP64)
            ));
        }
        c.push_str("    putchar('\\n');\n    return 0;\n}\n");
        let dir = std::env::temp_dir().join(format!("aye-f2i-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (src, exe) = (dir.join("t.c"), dir.join("t"));
        std::fs::write(&src, &c).unwrap();
        let st = std::process::Command::new("clang")
            .args(["-O2", "-o"])
            .arg(&exe)
            .arg(&src)
            .status()
            .expect("clang");
        assert!(st.success(), "clang failed on {}", src.display());
        let out = std::process::Command::new(&exe).output().unwrap();
        let got = String::from_utf8(out.stdout).unwrap();
        let got: Vec<char> = got.trim().chars().collect();
        assert_eq!(got.len(), t.len());
        for ((it, ft, x, ok), g) in t.iter().zip(got) {
            assert_eq!(g == '1', *ok, "{x} ({ft:?}) as {} at run time", it.name());
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
