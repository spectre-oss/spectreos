package projectxdc

import (
	"archive/zip"
	"embed"
	"io"
)

//go:embed index.html style.css app.js manifest.toml chevron-right.svg HEROICONS-LICENSE.txt
var files embed.FS

func Pack(out io.Writer) error {
	archive := zip.NewWriter(out)
	for _, name := range []string{"index.html", "style.css", "app.js", "manifest.toml", "chevron-right.svg", "HEROICONS-LICENSE.txt"} {
		content, err := files.ReadFile(name)
		if err != nil {
			return err
		}
		entry, err := archive.Create(name)
		if err != nil {
			return err
		}
		if _, err := entry.Write(content); err != nil {
			return err
		}
	}
	return archive.Close()
}
