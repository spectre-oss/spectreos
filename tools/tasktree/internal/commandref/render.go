package commandref

import (
	"fmt"
	"io"
	"os"
	"strings"

	"gopkg.in/yaml.v3"
)

type blueprint struct {
	Version     int
	Program     string
	Description string
	State       string
	Groups      []struct {
		Name     string
		Commands []struct {
			Usage   string
			Summary string
		}
	}
}

// RenderFile reads a versioned blueprint and writes its plain-text reference.
func RenderFile(out io.Writer, path string) error {
	file, err := os.Open(path)
	if err != nil {
		return err
	}
	defer file.Close()

	var spec blueprint
	decoder := yaml.NewDecoder(file)
	decoder.KnownFields(true)
	if err := decoder.Decode(&spec); err != nil {
		return fmt.Errorf("decode %s: %w", path, err)
	}
	var extra any
	if err := decoder.Decode(&extra); err != io.EOF {
		return fmt.Errorf("%s must contain a single YAML document", path)
	}
	if spec.Version != 1 || spec.Program == "" || len(spec.Groups) == 0 {
		return fmt.Errorf("%s requires version 1, a program name, and command groups", path)
	}

	var content strings.Builder
	fmt.Fprintf(&content, "%s\n\n%s\nState file: %s\n", spec.Program, spec.Description, spec.State)
	for _, group := range spec.Groups {
		if group.Name == "" || len(group.Commands) == 0 {
			return fmt.Errorf("each group requires a name and commands")
		}
		fmt.Fprintf(&content, "\n# %s\n", group.Name)
		for _, command := range group.Commands {
			if command.Usage == "" || command.Summary == "" {
				return fmt.Errorf("each command in %q requires usage and a summary", group.Name)
			}
			fmt.Fprintf(&content, "%s\n  %s\n", command.Usage, command.Summary)
		}
	}
	_, err = io.WriteString(out, content.String())
	return err
}
