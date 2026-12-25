use ndarray::{s, Array, Array1, Array2, ArrayView2, Axis, Dimension, Zip};
use rand::rngs::StdRng;
use rand::{seq::SliceRandom, Rng, SeedableRng};
use std::error::Error;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Dataset {
    features: Array2<f32>,
    labels: Vec<usize>,
    classes: usize,
}

fn read_dataset(path: &Path, labeled: bool) -> Result<Dataset> {
    let file = File::open(path)?;
    let bytes = file.metadata()?.len();
    let mut lines = BufReader::new(file).lines();
    let header = lines.next().ok_or("missing dimensions")??;
    let dimensions = header
        .split_whitespace()
        .map(str::parse::<u32>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let [rows, cols, classes] = dimensions.as_slice() else {
        return Err("expected rows, features and classes".into());
    };
    let (rows, cols, classes) = (*rows as usize, *cols as usize, *classes as usize);
    let count = rows.checked_mul(cols).ok_or("dataset too large")?;
    if rows == 0 || cols == 0 || classes == 0 || count as u64 > bytes {
        return Err("invalid dataset dimensions".into());
    }
    let mut features = Vec::new();
    features.try_reserve_exact(count)?;
    let mut labels = Vec::new();
    if labeled {
        labels.try_reserve_exact(rows)?;
    }
    for _ in 0..rows {
        let line = lines.next().ok_or("missing row")??;
        let mut fields = line.split_whitespace();
        if labeled {
            let label = fields.next().ok_or("missing label")?.parse::<usize>()?;
            if label >= classes {
                return Err("label outside class range".into());
            }
            labels.push(label);
        }
        for _ in 0..cols {
            let val = fields.next().ok_or("missing feature")?.parse::<f32>()?;
            if !val.is_finite() {
                return Err("non-finite feature".into());
            }
            features.push(val);
        }
        if fields.next().is_some() {
            return Err("extra feature".into());
        }
    }
    if lines.next().is_some() {
        return Err("extra rows".into());
    }
    Ok(Dataset {
        features: Array2::from_shape_vec((rows, cols), features)?,
        labels,
        classes,
    })
}

struct Parameter<D: Dimension> {
    value: Array<f32, D>,
    mean: Array<f32, D>,
    variance: Array<f32, D>,
}

impl<D: Dimension> Parameter<D> {
    fn new(value: Array<f32, D>) -> Self {
        Self {
            mean: Array::zeros(value.raw_dim()),
            variance: Array::zeros(value.raw_dim()),
            value,
        }
    }

    fn update(&mut self, gradient: &Array<f32, D>, corrections: (f32, f32)) {
        Zip::from(&mut self.value)
            .and(&mut self.mean)
            .and(&mut self.variance)
            .and(gradient)
            .for_each(|value, mean, variance, &g| {
                *mean = 0.9 * *mean + 0.1 * g;
                *variance = 0.999 * *variance + 0.001 * g * g;
                *value -=
                    0.001 * (*mean * corrections.0) / ((*variance * corrections.1).sqrt() + 1e-8);
            });
    }
}

struct Layer {
    weight: Parameter<ndarray::Ix2>,
    bias: Parameter<ndarray::Ix1>,
}

impl Layer {
    fn new(inputs: usize, outputs: usize, rng: &mut StdRng) -> Self {
        let bound = 1.0 / (inputs as f32).sqrt();
        Self {
            weight: Parameter::new(Array2::from_shape_simple_fn((inputs, outputs), || {
                rng.gen_range(-bound..bound)
            })),
            bias: Parameter::new(Array1::from_shape_simple_fn(outputs, || {
                rng.gen_range(-bound..bound)
            })),
        }
    }

    fn forward(&self, input: ArrayView2<f32>) -> Array2<f32> {
        input.dot(&self.weight.value) + &self.bias.value
    }

    fn update(&mut self, input: &Array2<f32>, gradient: &Array2<f32>, corrections: (f32, f32)) {
        self.weight.update(&input.t().dot(gradient), corrections);
        self.bias.update(&gradient.sum_axis(Axis(0)), corrections);
    }
}

fn relu(mut values: Array2<f32>) -> Array2<f32> {
    values.mapv_inplace(|v| v.max(0.0));
    values
}

fn relu_gradient(mut gradient: Array2<f32>, activation: &Array2<f32>) -> Array2<f32> {
    Zip::from(&mut gradient).and(activation).for_each(|g, &a| {
        if a == 0.0 {
            *g = 0.0;
        }
    });
    gradient
}

fn fit(train: &Dataset, rng: &mut StdRng) -> [Layer; 3] {
    let mut layers = [
        Layer::new(train.features.ncols(), 128, rng),
        Layer::new(128, 128, rng),
        Layer::new(128, train.classes, rng),
    ];
    let [first, second, last] = &mut layers;
    let mut order: Vec<_> = (0..train.features.nrows()).collect();
    let mut step = 0;
    for _ in 0..10 {
        order.shuffle(rng);
        for batch in order.chunks(64) {
            let input = train.features.select(Axis(0), batch);
            let h1 = relu(first.forward(input.view()));
            let h2 = relu(second.forward(h1.view()));
            let mut d3 = last.forward(h2.view());
            for (mut row, &index) in d3.rows_mut().into_iter().zip(batch) {
                let top = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                row.mapv_inplace(|v| (v - top).exp());
                row /= row.sum();
                row[train.labels[index]] -= 1.0;
                row /= batch.len() as f32;
            }
            let d2 = relu_gradient(d3.dot(&last.weight.value.t()), &h2);
            let d1 = relu_gradient(d2.dot(&second.weight.value.t()), &h1);
            step += 1;
            let corrections = (
                (1.0 - 0.9_f64.powi(step)).recip() as f32,
                (1.0 - 0.999_f64.powi(step)).recip() as f32,
            );
            last.update(&h2, &d3, corrections);
            second.update(&h1, &d2, corrections);
            first.update(&input, &d1, corrections);
        }
    }
    layers
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [training, testing, output] = args.as_slice() else {
        return Err("usage: train TRAIN TEST OUT".into());
    };
    let train = read_dataset(training.as_ref(), true)?;
    let test = read_dataset(testing.as_ref(), false)?;
    if train.features.ncols() != test.features.ncols() || train.classes != test.classes {
        return Err("training and test dimensions differ".into());
    }
    let [first, second, last] = fit(&train, &mut StdRng::seed_from_u64(7));
    let mut predictions = Vec::new();
    for start in (0..test.features.nrows()).step_by(1000) {
        let end = (start + 1000).min(test.features.nrows());
        let h1 = relu(first.forward(test.features.slice(s![start..end, ..])));
        let h2 = relu(second.forward(h1.view()));
        let scores = last.forward(h2.view());
        for row in scores.rows() {
            let mut best = 0;
            for (i, v) in row.iter().enumerate().skip(1) {
                if *v > row[best] {
                    best = i;
                }
            }
            writeln!(predictions, "{best}")?;
        }
    }
    std::fs::write(output, predictions)?;
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("train: {e}");
        std::process::exit(1);
    }
}
