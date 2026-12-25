package main

import (
	"bytes"
	"html/template"
	"os"
	"strings"
)

type Entry struct{ Slug, Title, Description string }

const head = `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>{{.}}</title></head><body><h1>{{.}}</h1>`

var pages = template.Must(template.New("site").Parse(`{{define "head"}}` + head + `{{end}}
{{define "index"}}{{template "head" "Field guide"}}<ul>{{range .}}<li><a href="{{.Slug}}.html">{{.Title}}</a></li>{{end}}</ul></body></html>{{end}}
{{define "detail"}}{{template "head" .Title}}<p>{{.Description}}</p><a href="index.html">Field guide</a></body></html>{{end}}`))

func writePage(filename string, name string, data any) {
	var body bytes.Buffer
	if err := pages.ExecuteTemplate(&body, name, data); err != nil {
		panic(err)
	}
	if err := os.WriteFile(filename, body.Bytes(), 0644); err != nil {
		panic(err)
	}
}

func main() {
	if len(os.Args) != 2 {
		os.Exit(2)
	}
	data, err := os.ReadFile(os.Args[1])
	if err != nil {
		panic(err)
	}
	var entries []Entry
	for _, row := range strings.Split(string(data), "\n") {
		if row == "" {
			continue
		}
		fields := strings.SplitN(row, "\t", 3)
		entry := Entry{fields[0], fields[1], fields[2]}
		entries = append(entries, entry)
		writePage(entry.Slug+".html", "detail", entry)
	}
	writePage("index.html", "index", entries)
}
