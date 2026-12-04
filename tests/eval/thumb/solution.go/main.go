// thumb IN OUT MAXSIDE: a thumbnail of a JPEG or PNG, written as JPEG
// (quality 85) or PNG by OUT's extension.
package main

import (
	"bytes"
	"encoding/binary"
	"errors"
	"fmt"
	"image"
	"image/jpeg"
	"image/png"
	"os"
	"strconv"
	"strings"

	"golang.org/x/image/draw"
)

func main() {
	if err := run(os.Args); err != nil {
		fmt.Fprintf(os.Stderr, "thumb: %v\n", err)
		os.Exit(1)
	}
}

func run(args []string) error {
	if len(args) != 4 {
		return errors.New("usage: thumb IN OUT MAXSIDE")
	}
	in, out := args[1], args[2]
	maxSide, err := strconv.Atoi(args[3])
	if err != nil || maxSide < 1 || maxSide > 16384 {
		return errors.New("MAXSIDE must be a number from 1 to 16384")
	}
	ext := strings.ToLower(out[strings.LastIndex(out, ".")+1:])
	if ext != "jpg" && ext != "jpeg" && ext != "png" {
		return errors.New("OUT must end in .jpg, .jpeg or .png")
	}

	data, err := os.ReadFile(in)
	if err != nil {
		return fmt.Errorf("cannot read %s", in)
	}
	src, format, err := image.Decode(bytes.NewReader(data))
	if err != nil {
		return fmt.Errorf("cannot decode %s: %v", in, err)
	}
	if ext != "png" && !isOpaque(src) {
		return errors.New("IN has transparency, which JPEG cannot hold")
	}
	orient := 1
	if format == "jpeg" {
		orient = exifOrientation(data)
	}

	// The size as shown, then scaled in the stored orientation.
	b := src.Bounds()
	w, h := b.Dx(), b.Dy()
	if orient >= 5 {
		w, h = h, w
	}
	tw, th := fit(w, h, maxSide)
	if orient >= 5 {
		tw, th = th, tw
	}
	var dst draw.Image
	if _, gray := src.(*image.Gray); gray {
		dst = image.NewGray(image.Rect(0, 0, tw, th))
	} else {
		dst = image.NewRGBA(image.Rect(0, 0, tw, th))
	}
	draw.CatmullRom.Scale(dst, dst.Bounds(), src, b, draw.Src, nil)
	img := orientImage(dst, orient)

	var buf bytes.Buffer
	if ext == "png" {
		err = png.Encode(&buf, img)
	} else {
		err = jpeg.Encode(&buf, img, &jpeg.Options{Quality: 85})
	}
	if err != nil {
		return fmt.Errorf("cannot encode: %v", err)
	}
	if err := os.WriteFile(out, buf.Bytes(), 0o644); err != nil {
		os.Remove(out)
		return fmt.Errorf("cannot write %s", out)
	}
	return nil
}

// fit gives the size whose longer side is max, the other side rounded
// half up and at least 1.
func fit(w, h, max int) (int, int) {
	scale := func(other, longer int) int {
		v := (2*other*max + longer) / (2 * longer)
		if v < 1 {
			v = 1
		}
		return v
	}
	if w >= h {
		return max, scale(h, w)
	}
	return scale(w, h), max
}

func isOpaque(img image.Image) bool {
	if o, ok := img.(interface{ Opaque() bool }); ok {
		return o.Opaque()
	}
	return true
}

// exifOrientation reads the Orientation tag (0x0112) of IFD0 in a JPEG's
// APP1 Exif segment: 1 to 8, 1 when absent or unreadable.
func exifOrientation(data []byte) int {
	p := 2
	for p+4 <= len(data) && data[p] == 0xFF {
		marker := data[p+1]
		n := int(binary.BigEndian.Uint16(data[p+2:]))
		if marker == 0xDA || n < 2 || p+2+n > len(data) {
			break
		}
		seg := data[p+4 : p+2+n]
		if marker == 0xE1 && len(seg) > 14 && string(seg[:6]) == "Exif\x00\x00" {
			return tiffOrientation(seg[6:])
		}
		p += 2 + n
	}
	return 1
}

func tiffOrientation(t []byte) int {
	var bo binary.ByteOrder
	switch string(t[:2]) {
	case "II":
		bo = binary.LittleEndian
	case "MM":
		bo = binary.BigEndian
	default:
		return 1
	}
	ifd := int(bo.Uint32(t[4:]))
	if ifd+2 > len(t) {
		return 1
	}
	count := int(bo.Uint16(t[ifd:]))
	for i := 0; i < count; i++ {
		e := ifd + 2 + 12*i
		if e+12 > len(t) {
			break
		}
		if bo.Uint16(t[e:]) == 0x0112 {
			if v := int(bo.Uint16(t[e+8:])); v >= 1 && v <= 8 {
				return v
			}
			return 1
		}
	}
	return 1
}

// orientImage turns or mirrors img so it shows as EXIF orientation o says.
func orientImage(img draw.Image, o int) image.Image {
	if o <= 1 || o > 8 {
		return img
	}
	b := img.Bounds()
	w, h := b.Dx(), b.Dy()
	dw, dh := w, h
	if o >= 5 {
		dw, dh = h, w
	}
	var out draw.Image
	if _, gray := img.(*image.Gray); gray {
		out = image.NewGray(image.Rect(0, 0, dw, dh))
	} else {
		out = image.NewRGBA(image.Rect(0, 0, dw, dh))
	}
	for y := 0; y < dh; y++ {
		for x := 0; x < dw; x++ {
			var sx, sy int
			switch o {
			case 2:
				sx, sy = w-1-x, y
			case 3:
				sx, sy = w-1-x, h-1-y
			case 4:
				sx, sy = x, h-1-y
			case 5:
				sx, sy = y, x
			case 6:
				sx, sy = y, h-1-x
			case 7:
				sx, sy = w-1-y, h-1-x
			case 8:
				sx, sy = w-1-y, x
			}
			out.Set(x, y, img.At(sx, sy))
		}
	}
	return out
}
