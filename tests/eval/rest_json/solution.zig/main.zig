//! items: a JSON REST service that keeps its items in memory.
const std = @import("std");
const Io = std.Io;
const http = std.http;
const Allocator = std.mem.Allocator;

const Item = struct {
    id: usize,
    name: []const u8,
};

const Store = struct {
    gpa: Allocator,
    io: Io,
    mutex: Io.Mutex = .init,
    items: std.ArrayList(Item) = .empty,
};

pub fn main(init: std.process.Init) !void {
    const args = try init.minimal.args.toSlice(init.arena.allocator());
    const port = if (args.len == 2) std.fmt.parseInt(u16, args[1], 10) catch null else null;
    if (port == null) {
        std.debug.print("usage: items <port>\n", .{});
        std.process.exit(2);
    }
    const io = init.io;
    const address = try Io.net.IpAddress.parse("127.0.0.1", port.?);
    var server = try address.listen(io, .{ .reuse_address = true });
    var store: Store = .{ .gpa = init.gpa, .io = io };

    var group: Io.Group = .init;
    defer group.cancel(io);
    while (true) {
        const stream = try server.accept(io);
        group.concurrent(io, serve, .{ &store, stream }) catch {
            stream.close(io);
        };
    }
}

/// Serves the requests of one connection until the client closes it.
fn serve(store: *Store, stream: Io.net.Stream) void {
    const io = store.io;
    defer stream.close(io);
    var recv_buffer: [8192]u8 = undefined;
    var send_buffer: [8192]u8 = undefined;
    var conn_reader = stream.reader(io, &recv_buffer);
    var conn_writer = stream.writer(io, &send_buffer);
    var server = http.Server.init(&conn_reader.interface, &conn_writer.interface);
    while (server.reader.state == .ready) {
        var request = server.receiveHead() catch return;
        handle(store, &request) catch return;
    }
}

fn handle(store: *Store, request: *http.Server.Request) !void {
    var arena_state = std.heap.ArenaAllocator.init(store.gpa);
    defer arena_state.deinit();
    const arena = arena_state.allocator();

    const method = request.head.method;
    const path = request.head.target;
    if (std.mem.eql(u8, path, "/items")) {
        if (method == .GET) return list(store, request, arena);
        if (method == .POST) return create(store, request, arena);
    } else if (std.mem.startsWith(u8, path, "/items/") and method == .GET) {
        if (std.fmt.parseInt(usize, path["/items/".len..], 10)) |id| {
            return one(store, request, arena, id);
        } else |_| {}
    }
    return respond(request, arena, .not_found, .{ .@"error" = "not found" });
}

fn list(store: *Store, request: *http.Server.Request, arena: Allocator) !void {
    store.mutex.lockUncancelable(store.io);
    const items = arena.dupe(Item, store.items.items) catch |err| {
        store.mutex.unlock(store.io);
        return err;
    };
    store.mutex.unlock(store.io);
    return respond(request, arena, .ok, .{ .items = items });
}

fn create(store: *Store, request: *http.Server.Request, arena: Allocator) !void {
    var body_buffer: [4096]u8 = undefined;
    const body_reader = try request.readerExpectContinue(&body_buffer);
    const body = body_reader.allocRemaining(arena, .limited(1 << 20)) catch
        return respond(request, arena, .bad_request, .{ .@"error" = "bad request" });
    const parsed = std.json.parseFromSliceLeaky(struct { name: []const u8 }, arena, body, .{
        .ignore_unknown_fields = true,
    }) catch return respond(request, arena, .bad_request, .{ .@"error" = "bad request" });

    const name = try store.gpa.dupe(u8, parsed.name);
    store.mutex.lockUncancelable(store.io);
    const item: Item = .{ .id = store.items.items.len + 1, .name = name };
    store.items.append(store.gpa, item) catch |err| {
        store.mutex.unlock(store.io);
        store.gpa.free(name);
        return err;
    };
    store.mutex.unlock(store.io);
    return respond(request, arena, .created, item);
}

fn one(store: *Store, request: *http.Server.Request, arena: Allocator, id: usize) !void {
    store.mutex.lockUncancelable(store.io);
    const found: ?Item = if (id >= 1 and id <= store.items.items.len) store.items.items[id - 1] else null;
    store.mutex.unlock(store.io);
    if (found) |item| return respond(request, arena, .ok, item);
    return respond(request, arena, .not_found, .{ .@"error" = "not found" });
}

fn respond(request: *http.Server.Request, arena: Allocator, status: http.Status, value: anytype) !void {
    const body = try std.fmt.allocPrint(arena, "{f}", .{std.json.fmt(value, .{})});
    try request.respond(body, .{
        .status = status,
        .extra_headers = &.{.{ .name = "content-type", .value = "application/json" }},
    });
}
