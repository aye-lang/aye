const std = @import("std");
const Allocator = std.mem.Allocator;

extern fn openblas_set_num_threads(count: c_int) void;
extern fn cblas_sgemm(order: c_int, trans_a: c_int, trans_b: c_int, m: c_int, n: c_int, k: c_int, alpha: f32, a: [*]const f32, lda: c_int, b: [*]const f32, ldb: c_int, beta: f32, c: [*]f32, ldc: c_int) void;

fn count(a: usize, b: usize) !usize {
    const product = @mulWithOverflow(a, b);
    if (product[1] != 0) return error.InvalidDimensions;
    return product[0];
}

const Data = struct {
    rows: usize,
    cols: usize,
    classes: usize,
    features: []f32,
    labels: []usize,

    fn read(io: std.Io, alloc: Allocator, path: []const u8, labeled: bool) !Data {
        const bytes = try std.Io.Dir.cwd().readFileAlloc(io, path, alloc, .limited(1 << 30));
        defer alloc.free(bytes);
        var lines = std.mem.splitScalar(u8, bytes, '\n');
        var header = std.mem.tokenizeAny(u8, lines.next() orelse return error.MissingHeader, " \t\r");
        const rows = try dimension(header.next());
        const cols = try dimension(header.next());
        const classes = try dimension(header.next());
        const elements = try count(rows, cols);
        if (header.next() != null or elements > bytes.len) return error.InvalidDimensions;
        const features = try alloc.alloc(f32, elements);
        const labels = try alloc.alloc(usize, if (labeled) rows else 0);
        for (0..rows) |r| {
            const line = lines.next() orelse return error.MissingRow;
            var fields = std.mem.tokenizeAny(u8, line, " \t\r");
            if (labeled) {
                labels[r] = try std.fmt.parseInt(usize, fields.next() orelse return error.MissingLabel, 10);
                if (labels[r] >= classes) return error.InvalidLabel;
            }
            for (features[r * cols ..][0..cols]) |*value| {
                value.* = try std.fmt.parseFloat(f32, fields.next() orelse return error.MissingFeature);
                if (!std.math.isFinite(value.*)) return error.NonfiniteFeature;
            }
            if (fields.next() != null) return error.ExtraFeature;
        }
        if (lines.next()) |extra| {
            if (extra.len != 0 or lines.next() != null) return error.ExtraRow;
        }
        return .{ .rows = rows, .cols = cols, .classes = classes, .features = features, .labels = labels };
    }

    fn dimension(word: ?[]const u8) !usize {
        const n = try std.fmt.parseInt(usize, word orelse return error.MissingDimension, 10);
        if (n == 0 or n > std.math.maxInt(c_int)) return error.InvalidDimensions;
        return n;
    }
};

const Random = struct {
    state: u64 = 7,

    fn next(self: *Random) u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        return self.state;
    }

    fn weight(self: *Random, bound: f32) f32 {
        const bits: f32 = @floatFromInt(self.next() >> 40);
        return (bits / 8388608.0 - 1.0) * bound;
    }
};

fn zero(alloc: Allocator, n: usize) ![]f32 {
    const buf = try alloc.alloc(f32, n);
    @memset(buf, 0);
    return buf;
}

fn multiply(m: usize, n: usize, k: usize, a: []const f32, trans_a: bool, b: []const f32, trans_b: bool, out: []f32) void {
    const no_trans = 111;
    const trans = 112;
    cblas_sgemm(101, if (trans_a) trans else no_trans, if (trans_b) trans else no_trans,
        @intCast(m), @intCast(n), @intCast(k), 1,
        a.ptr, @intCast(if (trans_a) m else k), b.ptr, @intCast(if (trans_b) k else n),
        0, out.ptr, @intCast(n));
}

const Parameter = struct {
    values: []f32,
    grads: []f32,
    first: []f32,
    second: []f32,

    fn init(alloc: Allocator, n: usize, bound: f32, rng: *Random) !Parameter {
        const values = try alloc.alloc(f32, n);
        for (values) |*w| w.* = rng.weight(bound);
        return .{ .values = values, .grads = try zero(alloc, n), .first = try zero(alloc, n), .second = try zero(alloc, n) };
    }

    fn update(self: Parameter, adjust_m: f32, adjust_v: f32) void {
        for (self.values, self.grads, self.first, self.second) |*w, g, *m, *v| {
            m.* = 0.9 * m.* + 0.1 * g;
            v.* = 0.999 * v.* + 0.001 * g * g;
            w.* -= 0.001 * m.* * adjust_m / (@sqrt(v.* * adjust_v) + 1e-8);
        }
    }
};

const batch_size = 64;
const Layer = struct {
    inputs: usize,
    outputs: usize,
    weights: Parameter,
    bias: Parameter,
    activations: []f32,
    delta: []f32,

    fn init(alloc: Allocator, inputs: usize, outputs: usize, rng: *Random) !Layer {
        const bound = 1.0 / @sqrt(@as(f32, @floatFromInt(inputs)));
        const capacity = try count(batch_size, outputs);
        return .{ .inputs = inputs, .outputs = outputs,
            .weights = try Parameter.init(alloc, try count(inputs, outputs), bound, rng),
            .bias = try Parameter.init(alloc, outputs, bound, rng),
            .activations = try alloc.alloc(f32, capacity), .delta = try alloc.alloc(f32, capacity) };
    }

    fn forward(self: Layer, x: []const f32, rows: usize, relu: bool) []const f32 {
        const out = self.activations[0 .. rows * self.outputs];
        multiply(rows, self.outputs, self.inputs, x, false, self.weights.values, false, out);
        for (0..rows) |r| {
            for (out[r * self.outputs ..][0..self.outputs], self.bias.values) |*value, bias| {
                value.* += bias;
                if (relu) value.* = @max(0, value.*);
            }
        }
        return out;
    }

    fn gradients(self: Layer, x: []const f32, rows: usize) void {
        multiply(self.inputs, self.outputs, rows, x, true, self.delta, false, self.weights.grads);
        @memset(self.bias.grads, 0);
        for (0..rows) |r| {
            for (self.bias.grads, self.delta[r * self.outputs ..][0..self.outputs]) |*grad, d| grad.* += d;
        }
    }

    fn propagate(self: Layer, previous: Layer, rows: usize) void {
        const d = previous.delta[0 .. rows * previous.outputs];
        multiply(rows, self.inputs, self.outputs, self.delta, false, self.weights.values, true, d);
        for (d, previous.activations[0..d.len]) |*value, activation| {
            if (activation <= 0) value.* = 0;
        }
    }
};

fn train(alloc: Allocator, data: Data, layers: *[3]Layer, rng: *Random) !void {
    const x = try alloc.alloc(f32, try count(batch_size, data.cols));
    const order = try alloc.alloc(usize, data.rows);
    for (order, 0..) |*index, i| index.* = i;
    var m_power: f64 = 1;
    var v_power: f64 = 1;
    for (0..10) |_| {
        var end = order.len;
        while (end > 1) : (end -= 1) {
            const i: usize = @intCast(rng.next() % end);
            std.mem.swap(usize, &order[i], &order[end - 1]);
        }
        var start: usize = 0;
        while (start < data.rows) : (start += batch_size) {
            const rows = @min(batch_size, data.rows - start);
            const batch = order[start..][0..rows];
            for (batch, 0..) |index, i| {
                @memcpy(x[i * data.cols ..][0..data.cols], data.features[index * data.cols ..][0..data.cols]);
            }
            const h1 = layers[0].forward(x, rows, true);
            const h2 = layers[1].forward(h1, rows, true);
            const scores = layers[2].forward(h2, rows, false);
            for (batch, 0..) |index, i| {
                const logits = scores[i * data.classes ..][0..data.classes];
                const delta = layers[2].delta[i * data.classes ..][0..data.classes];
                var high = logits[0];
                for (logits) |score| high = @max(high, score);
                var sum: f32 = 0;
                for (logits, delta) |score, *d| {
                    d.* = @exp(score - high);
                    sum += d.*;
                }
                for (delta, 0..) |*d, j| {
                    const target: f32 = if (j == data.labels[index]) 1 else 0;
                    d.* = (d.* / sum - target) / @as(f32, @floatFromInt(rows));
                }
            }
            layers[2].propagate(layers[1], rows);
            layers[1].propagate(layers[0], rows);
            layers[0].gradients(x, rows);
            layers[1].gradients(h1, rows);
            layers[2].gradients(h2, rows);
            m_power *= 0.9;
            v_power *= 0.999;
            for (layers) |layer| {
                layer.weights.update(@floatCast(1 / (1 - m_power)), @floatCast(1 / (1 - v_power)));
                layer.bias.update(@floatCast(1 / (1 - m_power)), @floatCast(1 / (1 - v_power)));
            }
        }
    }
}

fn run(init: std.process.Init) !void {
    const alloc = init.arena.allocator();
    const args = try init.minimal.args.toSlice(alloc);
    if (args.len != 4) return error.Usage;
    const training = try Data.read(init.io, alloc, args[1], true);
    const samples = try Data.read(init.io, alloc, args[2], false);
    if (samples.cols != training.cols or samples.classes != training.classes) return error.ShapeMismatch;
    openblas_set_num_threads(1);
    var rng: Random = .{};
    var layers = [3]Layer{
        try Layer.init(alloc, training.cols, 128, &rng),
        try Layer.init(alloc, 128, 128, &rng),
        try Layer.init(alloc, 128, training.classes, &rng),
    };
    try train(alloc, training, &layers, &rng);
    var result: std.ArrayList(u8) = .empty;
    var start: usize = 0;
    while (start < samples.rows) : (start += batch_size) {
        const rows = @min(batch_size, samples.rows - start);
        const h1 = layers[0].forward(samples.features[start * samples.cols ..], rows, true);
        const h2 = layers[1].forward(h1, rows, true);
        const scores = layers[2].forward(h2, rows, false);
        for (0..rows) |i| {
            const row = scores[i * samples.classes ..][0..samples.classes];
            var best: usize = 0;
            for (row, 0..) |value, j| {
                if (value > row[best]) best = j;
            }
            var digits: [32]u8 = undefined;
            try result.appendSlice(alloc, try std.fmt.bufPrint(&digits, "{d}\n", .{best}));
        }
    }
    try std.Io.Dir.cwd().writeFile(init.io, .{ .sub_path = args[3], .data = result.items });
}

pub fn main(init: std.process.Init) void {
    run(init) catch |err| {
        std.debug.print("train: {s}\n", .{@errorName(err)});
        std.process.exit(1);
    };
}
