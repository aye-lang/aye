import numpy as np

from train_data import run


def predict(features, labels, samples, classes):
    rng = np.random.default_rng(7)
    widths = [features.shape[1], 128, 128, classes]
    params = []
    for inputs, outputs in zip(widths, widths[1:]):
        bound = 1 / np.sqrt(inputs)
        params.extend(
            rng.uniform(-bound, bound, shape).astype(np.float32)
            for shape in ((inputs, outputs), (outputs,))
        )
    w1, b1, w2, b2, w3, b3 = params
    first = [np.zeros_like(p) for p in params]
    second = [np.zeros_like(p) for p in params]
    step = 0

    def forward(batch):
        h1 = np.maximum(batch @ w1 + b1, 0)
        h2 = np.maximum(h1 @ w2 + b2, 0)
        return h1, h2, h2 @ w3 + b3

    for _ in range(10):
        order = rng.permutation(len(labels))
        for start in range(0, len(order), 64):
            batch = order[start:start + 64]
            x = features[batch]
            h1, h2, scores = forward(x)
            grad = np.exp(scores - scores.max(axis=1, keepdims=True))
            grad /= grad.sum(axis=1, keepdims=True)
            grad[np.arange(len(batch)), labels[batch]] -= 1
            grad /= len(batch)
            d2 = (grad @ w3.T) * (h2 > 0)
            d1 = (d2 @ w2.T) * (h1 > 0)
            gradients = (x.T @ d1, d1.sum(axis=0), h1.T @ d2, d2.sum(axis=0),
                         h2.T @ grad, grad.sum(axis=0))
            step += 1
            for p, m, v, g in zip(params, first, second, gradients):
                m *= 0.9
                m += 0.1 * g
                v *= 0.999
                v += 0.001 * g * g
                p -= 0.001 * (m / (1 - 0.9**step)) / (np.sqrt(v / (1 - 0.999**step)) + 1e-8)
    return np.concatenate([
        forward(samples[i:i + 1000])[2].argmax(axis=1)
        for i in range(0, len(samples), 1000)
    ])


if __name__ == "__main__":
    raise SystemExit(run(predict))
