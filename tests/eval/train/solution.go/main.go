package main

import (
	"bufio"
	"errors"
	"fmt"
	"math"
	"math/rand"
	"os"
	"slices"
	"strconv"
	"strings"

	"gonum.org/v1/gonum/mat"
)

type data struct {
	x       *mat.Dense
	labels  []int
	classes int
}

func readData(path string, labeled bool) (*data, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	invalid := errors.New("invalid dataset: " + path)
	s := bufio.NewScanner(f)
	if !s.Scan() {
		return nil, invalid
	}
	header := strings.Fields(s.Text())
	if len(header) != 3 {
		return nil, invalid
	}
	dims := make([]int, 3)
	for i, token := range header {
		dims[i], err = strconv.Atoi(token)
		if err != nil || dims[i] <= 0 || uint64(dims[i]) > math.MaxUint32 {
			return nil, invalid
		}
	}
	rows, cols, classes := dims[0], dims[1], dims[2]
	stat, err := f.Stat()
	if err != nil {
		return nil, err
	}
	if int64(rows) > stat.Size()/int64(cols) || rows > math.MaxInt/8/cols {
		return nil, invalid
	}
	var values []float64
	var labels []int
	for row := 0; row < rows; row++ {
		if !s.Scan() {
			return nil, invalid
		}
		fields := strings.Fields(s.Text())
		if labeled {
			if len(fields) == 0 {
				return nil, invalid
			}
			y, e := strconv.Atoi(fields[0])
			if e != nil || y < 0 || y >= classes {
				return nil, invalid
			}
			labels = append(labels, y)
			fields = fields[1:]
		}
		if len(fields) != cols {
			return nil, invalid
		}
		for _, token := range fields {
			x, e := strconv.ParseFloat(token, 64)
			if e != nil || math.IsNaN(x) || math.IsInf(x, 0) {
				return nil, invalid
			}
			values = append(values, x)
		}
	}
	if s.Scan() || s.Err() != nil {
		return nil, invalid
	}
	return &data{mat.NewDense(rows, cols, values), labels, classes}, nil
}

type layer struct {
	weights        *mat.Dense
	bias           []float64
	wm, wv, bm, bv []float64
}

func newLayer(in, out int, r *rand.Rand) *layer {
	bound := 1 / math.Sqrt(float64(in))
	values, bias := make([]float64, in*out), make([]float64, out)
	for _, v := range [][]float64{values, bias} {
		for i := range v {
			v[i] = (r.Float64()*2 - 1) * bound
		}
	}
	return &layer{mat.NewDense(in, out, values), bias, make([]float64, len(values)), make([]float64, len(values)), make([]float64, out), make([]float64, out)}
}

func forward(layers []*layer, input *mat.Dense) []*mat.Dense {
	acts := []*mat.Dense{input}
	for i, l := range layers {
		y := new(mat.Dense)
		y.Mul(acts[i], l.weights)
		values := y.RawMatrix().Data
		for j := range values {
			values[j] += l.bias[j%len(l.bias)]
			if i+1 < len(layers) && values[j] < 0 {
				values[j] = 0
			}
		}
		acts = append(acts, y)
	}
	return acts
}

func adam(params, grad, m, v []float64, step int) {
	mScale := 1 - math.Pow(0.9, float64(step))
	vScale := 1 - math.Pow(0.999, float64(step))
	for j, g := range grad {
		m[j] = 0.9*m[j] + 0.1*g
		v[j] = 0.999*v[j] + 0.001*g*g
		params[j] -= 0.001 * (m[j] / mScale) / (math.Sqrt(v[j]/vScale) + 1e-8)
	}
}

func train(d *data, r *rand.Rand) []*layer {
	rows, cols := d.x.Dims()
	layers := []*layer{newLayer(cols, 128, r), newLayer(128, 128, r), newLayer(128, d.classes, r)}
	step := 0
	for epoch := 0; epoch < 10; epoch++ {
		order := r.Perm(rows)
		for start := 0; start < rows; start += 64 {
			batch := order[start:min(start+64, rows)]
			x := mat.NewDense(len(batch), cols, nil)
			for j, id := range batch {
				copy(x.RawRowView(j), d.x.RawRowView(id))
			}
			acts := forward(layers, x)
			gradient := acts[len(layers)]
			for j, id := range batch {
				p := gradient.RawRowView(j)
				top := p[0]
				for _, v := range p {
					top = math.Max(top, v)
				}
				var sum float64
				for k := range p {
					p[k] = math.Exp(p[k] - top)
					sum += p[k]
				}
				for k := range p {
					p[k] /= sum
				}
				p[d.labels[id]]--
				for k := range p {
					p[k] /= float64(len(batch))
				}
			}
			step++
			for i := len(layers) - 1; i >= 0; i-- {
				l := layers[i]
				var dw, dx mat.Dense
				dw.Mul(acts[i].T(), gradient)
				db := make([]float64, len(l.bias))
				for j := range batch {
					for k, v := range gradient.RawRowView(j) {
						db[k] += v
					}
				}
				if i > 0 {
					dx.Mul(gradient, l.weights.T())
					v := dx.RawMatrix().Data
					for j, a := range acts[i].RawMatrix().Data {
						if a <= 0 {
							v[j] = 0
						}
					}
				}
				adam(l.weights.RawMatrix().Data, dw.RawMatrix().Data, l.wm, l.wv, step)
				adam(l.bias, db, l.bm, l.bv, step)
				gradient = &dx
			}
		}
	}
	return layers
}

func run(args []string) error {
	if len(args) != 3 {
		return errors.New("usage: train TRAIN TEST OUT")
	}
	training, err := readData(args[0], true)
	if err != nil {
		return err
	}
	samples, err := readData(args[1], false)
	if err != nil {
		return err
	}
	_, cols := training.x.Dims()
	rows, testCols := samples.x.Dims()
	if testCols != cols || training.classes != samples.classes {
		return errors.New("inconsistent dimensions")
	}
	classes := slices.Clone(training.labels)
	slices.Sort(classes)
	classes = slices.Compact(classes)
	if cols > math.MaxInt/8/128 || len(classes) > math.MaxInt/8/128 {
		return errors.New("model dimensions exceed address space")
	}
	for i, label := range training.labels {
		training.labels[i], _ = slices.BinarySearch(classes, label)
	}
	training.classes = len(classes)
	layers := train(training, rand.New(rand.NewSource(7)))
	var out strings.Builder
	for first := 0; first < rows; first += 1000 {
		end := min(first+1000, rows)
		acts := forward(layers, samples.x.Slice(first, end, 0, cols).(*mat.Dense))
		for j := 0; j < end-first; j++ {
			logits := acts[len(layers)].RawRowView(j)
			best := 0
			for k, v := range logits {
				if v > logits[best] {
					best = k
				}
			}
			fmt.Fprintln(&out, classes[best])
		}
	}
	return os.WriteFile(args[2], []byte(out.String()), 0666)
}

func main() {
	if err := run(os.Args[1:]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
