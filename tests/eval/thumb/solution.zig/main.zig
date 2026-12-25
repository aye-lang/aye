//! thumb IN OUT MAXSIDE: a thumbnail of a JPEG or PNG, written as JPEG
//! (quality 85) or PNG by OUT's extension. JPEG through libturbojpeg, PNG
//! through libpng's simplified API; the resize (Lanczos-3) and the EXIF
//! orientation are done here.
//!
//! Built with: zig build-exe -O ReleaseSafe main.zig -lc -lturbojpeg -lpng16 -lz

const std = @import("std");
const Allocator = std.mem.Allocator;

// The C functions used, declared by hand: Zig 0.17 has no @cImport, and
// `zig build-exe main.zig` takes no translated header.
const tj = struct {
    const Handle = ?*anyopaque;
    const ScalingFactor = extern struct { num: c_int, denom: c_int };
    const pf_rgb: c_int = 0;
    const pf_gray: c_int = 6;
    const samp_420: c_int = 2;
    const samp_gray: c_int = 3;
    const cs_gray: c_int = 2;
    const flag_accuratedct: c_int = 4096;
    extern fn tjInitDecompress() Handle;
    extern fn tjInitCompress() Handle;
    extern fn tjDestroy(h: Handle) c_int;
    extern fn tjDecompressHeader3(h: Handle, buf: [*]const u8, size: c_ulong, w: *c_int, ht: *c_int, samp: *c_int, cs: *c_int) c_int;
    extern fn tjGetScalingFactors(n: *c_int) ?[*]const ScalingFactor;
    extern fn tjDecompress2(h: Handle, buf: [*]const u8, size: c_ulong, dst: [*]u8, w: c_int, pitch: c_int, ht: c_int, pf: c_int, flags: c_int) c_int;
    extern fn tjCompress2(h: Handle, src: [*]const u8, w: c_int, pitch: c_int, ht: c_int, pf: c_int, out: *?[*]u8, size: *c_ulong, samp: c_int, quality: c_int, flags: c_int) c_int;
    extern fn tjFree(buf: ?[*]u8) void;
    extern fn tjGetErrorStr2(h: Handle) [*:0]const u8;
};

const png = struct {
    const Image = extern struct {
        opaque_: ?*anyopaque = null,
        version: u32 = 1, // PNG_IMAGE_VERSION
        width: u32 = 0,
        height: u32 = 0,
        format: u32 = 0,
        flags: u32 = 0,
        colormap_entries: u32 = 0,
        warning_or_error: u32 = 0,
        message: [64]u8 = @splat(0),
    };
    const flag_alpha: u32 = 1;
    const flag_color: u32 = 2;
    extern fn png_image_begin_read_from_memory(img: *Image, mem: [*]const u8, size: usize) c_int;
    extern fn png_image_finish_read(img: *Image, background: ?*const anyopaque, buf: [*]u8, stride: i32, colormap: ?*anyopaque) c_int;
    extern fn png_image_free(img: *Image) void;
    extern fn png_image_write_to_memory(img: *Image, mem: ?[*]u8, size: *usize, to8: c_int, buf: [*]const u8, stride: i32, colormap: ?*const anyopaque) c_int;
};

/// 8-bit pixels, `ch` bytes each (1 gray, 2 gray+alpha, 3 RGB, 4 RGBA).
const Pixels = struct {
    w: usize,
    h: usize,
    ch: usize,
    data: []u8,
};

/// The C library's message of the last decode or encode error, copied
/// (the library's own buffer goes with its handle).
var message_buf: [200]u8 = undefined;
var lib_message: []const u8 = "";

fn setMessage(m: []const u8) void {
    const n = @min(m.len, message_buf.len);
    @memcpy(message_buf[0..n], m[0..n]);
    lib_message = message_buf[0..n];
}

fn why(e: anyerror) []const u8 {
    return if (e == error.OutOfMemory) "out of memory" else lib_message;
}

fn fail(comptime fmt: []const u8, args: anytype) noreturn {
    std.debug.print("thumb: " ++ fmt ++ "\n", args);
    std.process.exit(1);
}

pub fn main(init: std.process.Init) void {
    const gpa = init.gpa;
    const io = init.io;
    const args = init.minimal.args.toSlice(init.arena.allocator()) catch fail("out of memory", .{});
    if (args.len != 4) fail("usage: thumb IN OUT MAXSIDE", .{});
    const in = args[1];
    const out = args[2];
    const max_side = std.fmt.parseInt(usize, args[3], 10) catch 0;
    if (max_side < 1 or max_side > 16384) fail("MAXSIDE must be a number from 1 to 16384", .{});
    const to_png = std.ascii.endsWithIgnoreCase(out, ".png");
    if (!to_png and !std.ascii.endsWithIgnoreCase(out, ".jpg") and !std.ascii.endsWithIgnoreCase(out, ".jpeg"))
        fail("OUT must end in .jpg, .jpeg or .png", .{});

    const cwd = std.Io.Dir.cwd();
    const data = cwd.readFileAlloc(io, in, gpa, .limited(1 << 30)) catch fail("cannot read {s}", .{in});
    defer gpa.free(data);

    var orient: u8 = 1;
    var img = if (data.len >= 3 and std.mem.eql(u8, data[0..3], "\xff\xd8\xff")) blk: {
        orient = exifOrientation(data);
        // The size as shown decides the scale of the decode.
        break :blk decodeJpeg(gpa, data, max_side, orient >= 5) catch |e| fail("cannot decode {s}: {s}", .{ in, why(e) });
    } else if (data.len >= 8 and std.mem.eql(u8, data[0..8], "\x89PNG\r\n\x1a\n"))
        decodePng(gpa, data) catch |e| fail("cannot decode {s}: {s}", .{ in, why(e) })
    else
        fail("{s} is not a JPEG or PNG", .{in});
    const decoded = img.data;
    defer gpa.free(decoded);

    if (!to_png and (img.ch == 2 or img.ch == 4)) {
        if (!isOpaque(img)) fail("{s} has transparency, which JPEG cannot hold", .{in});
        dropAlpha(&img);
    }

    // The size as shown, then scaled in the stored orientation and turned.
    const turned = orient >= 5;
    const shown_w = if (turned) img.h else img.w;
    const shown_h = if (turned) img.w else img.h;
    const tw, const th = fit(shown_w, shown_h, max_side);
    const small = resize(gpa, img, if (turned) th else tw, if (turned) tw else th) catch fail("out of memory", .{});
    defer gpa.free(small.data);
    const shown = orientPixels(gpa, small, orient) catch fail("out of memory", .{});
    defer if (shown.data.ptr != small.data.ptr) gpa.free(shown.data);

    const encoded = (if (to_png) encodePng(gpa, shown) else encodeJpeg(gpa, shown)) catch |e|
        fail("cannot encode: {s}", .{why(e)});
    defer gpa.free(encoded);
    cwd.writeFile(io, .{ .sub_path = out, .data = encoded }) catch {
        cwd.deleteFile(io, out) catch {};
        fail("cannot write {s}", .{out});
    };
}

/// The size whose longer side is `max`, the other side rounded half up
/// and at least 1.
fn fit(w: usize, h: usize, max: usize) struct { usize, usize } {
    const scale = struct {
        fn f(other: usize, longer: usize, m: usize) usize {
            return @max(1, (2 * other * m + longer) / (2 * longer));
        }
    }.f;
    if (w >= h) return .{ max, scale(h, w, max) };
    return .{ scale(w, h, max), max };
}

/// Decodes a JPEG to gray or RGB at the smallest TurboJPEG scale that is
/// still at least the thumbnail's size, so the resize has pixels to filter.
fn decodeJpeg(gpa: Allocator, data: []const u8, max_side: usize, turned: bool) !Pixels {
    const h = tj.tjInitDecompress() orelse return error.OutOfMemory;
    defer _ = tj.tjDestroy(h);
    var w: c_int = 0;
    var ht: c_int = 0;
    var samp: c_int = 0;
    var cs: c_int = 0;
    if (tj.tjDecompressHeader3(h, data.ptr, @intCast(data.len), &w, &ht, &samp, &cs) != 0) {
        setMessage(std.mem.span(tj.tjGetErrorStr2(h)));
        return error.BadJpeg;
    }
    if (w <= 0 or ht <= 0) return error.BadJpeg;
    const sw: usize = @intCast(w);
    const sh: usize = @intCast(ht);
    const tw, const th = if (turned) blk: {
        const a, const b = fit(sh, sw, max_side);
        break :blk .{ b, a };
    } else fit(sw, sh, max_side);

    var n: c_int = 0;
    const factors = tj.tjGetScalingFactors(&n) orelse return error.BadJpeg;
    var dw = sw;
    var dh = sh;
    for (factors[0..@intCast(n)]) |f| {
        if (f.num > f.denom) continue;
        const fw = scaled(sw, f);
        const fh = scaled(sh, f);
        if (fw >= tw and fh >= th and fw * fh < dw * dh) {
            dw = fw;
            dh = fh;
        }
    }
    const gray = samp == tj.samp_gray or cs == tj.cs_gray;
    const ch: usize = if (gray) 1 else 3;
    const buf = try gpa.alloc(u8, dw * dh * ch);
    errdefer gpa.free(buf);
    // -1 on an error and on a warning such as a truncated file.
    if (tj.tjDecompress2(h, data.ptr, @intCast(data.len), buf.ptr, @intCast(dw), 0, @intCast(dh), if (gray) tj.pf_gray else tj.pf_rgb, tj.flag_accuratedct) != 0) {
        setMessage(std.mem.span(tj.tjGetErrorStr2(h)));
        return error.BadJpeg;
    }
    return .{ .w = dw, .h = dh, .ch = ch, .data = buf };
}

fn scaled(dim: usize, f: tj.ScalingFactor) usize {
    const num: usize = @intCast(f.num);
    const denom: usize = @intCast(f.denom);
    return (dim * num + denom - 1) / denom;
}

/// Decodes a PNG to 8-bit gray, gray+alpha, RGB or RGBA, as it has color
/// and alpha.
fn decodePng(gpa: Allocator, data: []const u8) !Pixels {
    var img: png.Image = .{};
    if (png.png_image_begin_read_from_memory(&img, data.ptr, data.len) == 0) return pngError(&img);
    defer png.png_image_free(&img);
    img.format &= png.flag_alpha | png.flag_color;
    const ch: usize = (if (img.format & png.flag_color != 0) @as(usize, 3) else 1) + (img.format & png.flag_alpha);
    const buf = try gpa.alloc(u8, @as(usize, img.width) * img.height * ch);
    errdefer gpa.free(buf);
    if (png.png_image_finish_read(&img, null, buf.ptr, 0, null) == 0) return pngError(&img);
    return .{ .w = img.width, .h = img.height, .ch = ch, .data = buf };
}

fn pngError(img: *png.Image) error{BadPng} {
    setMessage(std.mem.sliceTo(&img.message, 0));
    return error.BadPng;
}

fn isOpaque(p: Pixels) bool {
    var i = p.ch - 1;
    while (i < p.data.len) : (i += p.ch) {
        if (p.data[i] != 255) return false;
    }
    return true;
}

/// Drops the alpha byte of every pixel in place.
fn dropAlpha(p: *Pixels) void {
    const ch = p.ch - 1;
    for (0..p.w * p.h) |i| {
        for (0..ch) |c| p.data[i * ch + c] = p.data[i * p.ch + c];
    }
    p.ch = ch;
    p.data.len = p.w * p.h * ch;
}

// Lanczos-3, widened by the scale when shrinking (so every source pixel
// counts); the edge pixels are repeated.
const radius = 3.0;

fn lanczos(x: f64) f64 {
    if (x == 0) return 1;
    if (x <= -radius or x >= radius) return 0;
    const px = std.math.pi * x;
    return radius * @sin(px) * @sin(px / radius) / (px * px);
}

/// The taps of a 1-D resize from `src` to `dst` samples: `n` per output
/// sample, as source indexes and normalized weights.
const Taps = struct {
    n: usize,
    index: []usize,
    weight: []f32,

    fn init(gpa: Allocator, src: usize, dst: usize) !Taps {
        const ratio = @as(f64, @floatFromInt(src)) / @as(f64, @floatFromInt(dst));
        const stretch = @max(1.0, ratio);
        const support = radius * stretch;
        const n: usize = @intFromFloat(@ceil(support) * 2 + 1);
        const index = try gpa.alloc(usize, dst * n);
        errdefer gpa.free(index);
        const weight = try gpa.alloc(f32, dst * n);
        for (0..dst) |i| {
            const center = (@as(f64, @floatFromInt(i)) + 0.5) * ratio;
            const first: i64 = @intFromFloat(@floor(center - support));
            var sum: f64 = 0;
            for (0..n) |k| {
                const j = first + @as(i64, @intCast(k));
                const wt = lanczos((@as(f64, @floatFromInt(j)) + 0.5 - center) / stretch);
                index[i * n + k] = @intCast(std.math.clamp(j, 0, @as(i64, @intCast(src - 1))));
                weight[i * n + k] = @floatCast(wt);
                sum += wt;
            }
            for (weight[i * n ..][0..n]) |*wt| wt.* = @floatCast(wt.* / sum);
        }
        return .{ .n = n, .index = index, .weight = weight };
    }

    fn deinit(t: Taps, gpa: Allocator) void {
        gpa.free(t.index);
        gpa.free(t.weight);
    }
};

/// A separable resize to `dw` x `dh`: rows first into a float buffer, then
/// columns.
fn resize(gpa: Allocator, src: Pixels, dw: usize, dh: usize) !Pixels {
    const ch = src.ch;
    const xt = try Taps.init(gpa, src.w, dw);
    defer xt.deinit(gpa);
    const yt = try Taps.init(gpa, src.h, dh);
    defer yt.deinit(gpa);

    const mid = try gpa.alloc(f32, dw * src.h * ch);
    defer gpa.free(mid);
    for (0..src.h) |y| {
        const row = src.data[y * src.w * ch ..][0 .. src.w * ch];
        for (0..dw) |x| {
            var acc: [4]f32 = @splat(0);
            for (xt.index[x * xt.n ..][0..xt.n], xt.weight[x * xt.n ..][0..xt.n]) |sx, wt| {
                for (0..ch) |c| acc[c] += wt * @as(f32, @floatFromInt(row[sx * ch + c]));
            }
            @memcpy(mid[(y * dw + x) * ch ..][0..ch], acc[0..ch]);
        }
    }

    const out = try gpa.alloc(u8, dw * dh * ch);
    errdefer gpa.free(out);
    const acc = try gpa.alloc(f32, dw * ch);
    defer gpa.free(acc);
    for (0..dh) |y| {
        @memset(acc, 0);
        for (yt.index[y * yt.n ..][0..yt.n], yt.weight[y * yt.n ..][0..yt.n]) |sy, wt| {
            for (acc, mid[sy * dw * ch ..][0 .. dw * ch]) |*a, v| a.* += wt * v;
        }
        for (out[y * dw * ch ..][0 .. dw * ch], acc) |*o, a| {
            o.* = @intFromFloat(std.math.clamp(@round(a), 0, 255));
        }
    }
    return .{ .w = dw, .h = dh, .ch = ch, .data = out };
}

/// The Orientation tag (0x0112) of IFD0 in a JPEG's APP1 Exif segment: 1
/// to 8, 1 when absent or unreadable.
fn exifOrientation(data: []const u8) u8 {
    var p: usize = 2;
    while (p + 4 <= data.len and data[p] == 0xFF) {
        const marker = data[p + 1];
        const n: usize = std.mem.readInt(u16, data[p + 2 ..][0..2], .big);
        if (marker == 0xDA or n < 2 or p + 2 + n > data.len) break;
        const seg = data[p + 4 .. p + 2 + n];
        if (marker == 0xE1 and seg.len > 14 and std.mem.eql(u8, seg[0..6], "Exif\x00\x00"))
            return tiffOrientation(seg[6..]);
        p += 2 + n;
    }
    return 1;
}

fn tiffOrientation(t: []const u8) u8 {
    const endian: std.builtin.Endian = if (std.mem.eql(u8, t[0..2], "II"))
        .little
    else if (std.mem.eql(u8, t[0..2], "MM"))
        .big
    else
        return 1;
    const ifd: usize = std.mem.readInt(u32, t[4..8], endian);
    if (ifd > t.len or t.len - ifd < 2) return 1;
    const count: usize = std.mem.readInt(u16, t[ifd..][0..2], endian);
    for (0..count) |i| {
        const e = ifd + 2 + 12 * i;
        if (e + 12 > t.len) break;
        if (std.mem.readInt(u16, t[e..][0..2], endian) == 0x0112) {
            const v = std.mem.readInt(u16, t[e + 8 ..][0..2], endian);
            return if (v >= 1 and v <= 8) @intCast(v) else 1;
        }
    }
    return 1;
}

/// Turns or mirrors `p` so it shows as EXIF orientation `o` says; `p`
/// itself when there is nothing to do.
fn orientPixels(gpa: Allocator, p: Pixels, o: u8) !Pixels {
    if (o <= 1) return p;
    const w = p.w;
    const h = p.h;
    const dw = if (o >= 5) h else w;
    const dh = if (o >= 5) w else h;
    const out = try gpa.alloc(u8, p.data.len);
    for (0..dh) |y| {
        for (0..dw) |x| {
            const sx, const sy = switch (o) {
                2 => .{ w - 1 - x, y },
                3 => .{ w - 1 - x, h - 1 - y },
                4 => .{ x, h - 1 - y },
                5 => .{ y, x },
                6 => .{ y, h - 1 - x },
                7 => .{ w - 1 - y, h - 1 - x },
                else => .{ w - 1 - y, x },
            };
            @memcpy(out[(y * dw + x) * p.ch ..][0..p.ch], p.data[(sy * w + sx) * p.ch ..][0..p.ch]);
        }
    }
    return .{ .w = dw, .h = dh, .ch = p.ch, .data = out };
}

fn encodeJpeg(gpa: Allocator, p: Pixels) ![]u8 {
    const h = tj.tjInitCompress() orelse return error.OutOfMemory;
    defer _ = tj.tjDestroy(h);
    var buf: ?[*]u8 = null;
    var size: c_ulong = 0;
    defer tj.tjFree(buf);
    const gray = p.ch == 1;
    if (tj.tjCompress2(h, p.data.ptr, @intCast(p.w), 0, @intCast(p.h), if (gray) tj.pf_gray else tj.pf_rgb, &buf, &size, if (gray) tj.samp_gray else tj.samp_420, 85, tj.flag_accuratedct) != 0) {
        setMessage(std.mem.span(tj.tjGetErrorStr2(h)));
        return error.JpegEncode;
    }
    return gpa.dupe(u8, buf.?[0..size]);
}

fn encodePng(gpa: Allocator, p: Pixels) ![]u8 {
    var img: png.Image = .{ .width = @intCast(p.w), .height = @intCast(p.h) };
    img.format = (if (p.ch >= 3) png.flag_color else 0) | (if (p.ch % 2 == 0) png.flag_alpha else 0);
    var size: usize = 0;
    if (png.png_image_write_to_memory(&img, null, &size, 0, p.data.ptr, 0, null) == 0) return pngError(&img);
    const buf = try gpa.alloc(u8, size);
    errdefer gpa.free(buf);
    if (png.png_image_write_to_memory(&img, buf.ptr, &size, 0, p.data.ptr, 0, null) == 0) return pngError(&img);
    return gpa.realloc(buf, size);
}
