import torch
from torch import nn

from train_data import run


def predict(features, labels, samples, classes):
    torch.manual_seed(7)
    x = torch.from_numpy(features)
    y = torch.from_numpy(labels)
    model = nn.Sequential(
        nn.Linear(features.shape[1], 128), nn.ReLU(),
        nn.Linear(128, 128), nn.ReLU(), nn.Linear(128, classes),
    )
    optimizer = torch.optim.Adam(model.parameters(), lr=0.001)
    for _ in range(10):
        for batch in torch.randperm(len(y)).split(64):
            optimizer.zero_grad()
            loss = nn.functional.cross_entropy(model(x[batch]), y[batch])
            loss.backward()
            optimizer.step()
    with torch.no_grad():
        return torch.cat([
            model(batch).argmax(dim=1)
            for batch in torch.from_numpy(samples).split(1000)
        ]).numpy()


if __name__ == "__main__":
    raise SystemExit(run(predict))
