const std = @import("std");
const Allocator = std.mem.Allocator;
const Buffer = std.ArrayList(u8);

fn text(out: *Buffer, alloc: Allocator, value: []const u8) !void {
    for (value) |byte| {
        switch (byte) {
            '&' => try out.appendSlice(alloc, "&amp;"),
            '<' => try out.appendSlice(alloc, "&lt;"),
            '>' => try out.appendSlice(alloc, "&gt;"),
            '"' => try out.appendSlice(alloc, "&quot;"),
            else => try out.append(alloc, byte),
        }
    }
}

fn head(out: *Buffer, alloc: Allocator, title: []const u8) !void {
    try out.appendSlice(alloc, "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>");
    try text(out, alloc, title);
    try out.appendSlice(alloc, "</title></head><body><h1>");
    try text(out, alloc, title);
    try out.appendSlice(alloc, "</h1>");
}

pub fn main(init: std.process.Init) !void {
    const args = try init.minimal.args.toSlice(init.arena.allocator());
    if (args.len != 2) return error.InvalidArguments;
    const alloc = init.gpa;
    const cwd = std.Io.Dir.cwd();
    const data = try cwd.readFileAlloc(init.io, args[1], alloc, .unlimited);
    defer alloc.free(data);
    var index: Buffer = .empty;
    defer index.deinit(alloc);
    var page: Buffer = .empty;
    defer page.deinit(alloc);
    try head(&index, alloc, "Field guide");
    try index.appendSlice(alloc, "<ul>");
    var rows = std.mem.tokenizeScalar(u8, data, '\n');
    while (rows.next()) |row| {
        var fields = std.mem.splitScalar(u8, row, '\t');
        const slug = fields.next() orelse return error.InvalidData;
        const title = fields.next() orelse return error.InvalidData;
        const description = fields.next() orelse return error.InvalidData;
        const file = try std.fmt.allocPrint(alloc, "{s}.html", .{slug});
        defer alloc.free(file);
        try index.appendSlice(alloc, "<li><a href=\"");
        try index.appendSlice(alloc, file);
        try index.appendSlice(alloc, "\">");
        try text(&index, alloc, title);
        try index.appendSlice(alloc, "</a></li>");
        page.clearRetainingCapacity();
        try head(&page, alloc, title);
        try page.appendSlice(alloc, "<p>");
        try text(&page, alloc, description);
        try page.appendSlice(alloc, "</p><a href=\"index.html\">Field guide</a></body></html>");
        try cwd.writeFile(init.io, .{ .sub_path = file, .data = page.items });
    }
    try index.appendSlice(alloc, "</ul></body></html>");
    try cwd.writeFile(init.io, .{ .sub_path = "index.html", .data = index.items });
}
