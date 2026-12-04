package main

import (
	"archive/zip"
	"context"
	"crypto/sha256"
	"embed"
	"encoding/hex"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
)

const (
	chunkSize   = 4096
	maxWasmSize = 2 * 1024 * 1024
)

//go:embed web
var web embed.FS

var apps = []struct{ role, name string }{
	{"designer", "AI Designer"},
	{"demo", "Design Demo"},
}

func writeApp(path, role, name string) (err error) {
	file, err := os.Create(path)
	if err != nil {
		return err
	}
	defer func() { err = errors.Join(err, file.Close()) }()
	archive := zip.NewWriter(file)
	defer func() { err = errors.Join(err, archive.Close()) }()

	entries := []struct{ name, source string }{
		{"manifest.toml", ""},
		{"index.html", "web/" + role + ".html"},
		{"app.js", "web/app.js"},
	}
	if role == "designer" {
		for _, asset := range []string{"designer.js", "designer.css"} {
			entries = append(entries, struct{ name, source string }{asset, "web/generated/" + asset})
		}
	}
	for _, entry := range entries {
		data := []byte(fmt.Sprintf("name = %q\n", name))
		if entry.source != "" {
			data, err = web.ReadFile(entry.source)
			if err != nil {
				return err
			}
		}
		writer, err := archive.Create(entry.name)
		if err != nil {
			return err
		}
		if _, err := writer.Write(data); err != nil {
			return err
		}
	}
	return nil
}

func packageApps(destination string) error {
	if err := os.MkdirAll(destination, 0755); err != nil {
		return err
	}
	for _, app := range apps {
		if err := writeApp(filepath.Join(destination, app.role+".xdc"), app.role, app.name); err != nil {
			return err
		}
	}
	return nil
}

type core struct {
	in  *json.Encoder
	out *json.Decoder
	id  int
}

func (c *core) call(result any, method string, params ...any) error {
	c.id++
	if params == nil {
		params = []any{}
	}
	request := struct {
		Version string `json:"jsonrpc"`
		ID      int    `json:"id"`
		Method  string `json:"method"`
		Params  []any  `json:"params"`
	}{"2.0", c.id, method, params}
	if err := c.in.Encode(request); err != nil {
		return fmt.Errorf("%s: write request: %w", method, err)
	}

	var response struct {
		ID     int
		Result json.RawMessage
		Error  *struct{ Message string }
	}
	if err := c.out.Decode(&response); err != nil {
		return fmt.Errorf("%s: read response: %w", method, err)
	}
	if response.ID != c.id {
		return fmt.Errorf("%s: unexpected response ID %d", method, response.ID)
	}
	if response.Error != nil {
		return fmt.Errorf("%s: %s", method, response.Error.Message)
	}
	if result != nil {
		return json.Unmarshal(response.Result, result)
	}
	return nil
}

func publish(c *core, account, chat uint) error {
	destination, err := os.MkdirTemp("", "ai-designer-")
	if err != nil {
		return err
	}
	defer os.RemoveAll(destination)
	if err := packageApps(destination); err != nil {
		return err
	}
	for _, app := range apps {
		var message uint
		attachment := map[string]string{
			"file": filepath.Join(destination, app.role+".xdc"), "viewtype": "Webxdc",
		}
		if err := c.call(&message, "send_msg", account, chat, attachment); err != nil {
			return err
		}
		fmt.Printf("%s message ID: %d\n", app.role, message)
	}
	return nil
}

func serve(c *core, account, designer, demo uint, wasm []byte) error {
	digest := fmt.Sprintf("%x", sha256.Sum256(wasm))
	for _, message := range []uint{designer, demo} {
		if err := c.call(nil, "send_webxdc_realtime_advertisement", account, message); err != nil {
			return err
		}
	}

	for {
		var envelope struct {
			ContextID uint
			Event     struct {
				Kind  string
				MsgID uint
				Data  []byte
			}
		}
		if err := c.call(&envelope, "get_next_event"); err != nil {
			return err
		}
		event := envelope.Event
		if envelope.ContextID != account || (event.MsgID != designer && event.MsgID != demo) {
			continue
		}
		switch event.Kind {
		case "WebxdcRealtimeAdvertisementReceived":
			if err := c.call(nil, "send_webxdc_realtime_advertisement", account, event.MsgID); err != nil {
				return err
			}
		case "WebxdcRealtimeData":
			data, err := chunkResponse(event.Data, wasm, digest)
			if err != nil {
				return err
			}
			if data != nil {
				numbers := make([]int, len(data))
				for index, value := range data {
					numbers[index] = int(value)
				}
				if err := c.call(nil, "send_webxdc_realtime_data", account, event.MsgID, numbers); err != nil {
					return err
				}
			}
		}
	}
}

func chunkResponse(data, wasm []byte, digest string) ([]byte, error) {
	var request struct {
		Type  string
		Token string
		Index *int
	}
	if len(data) > 1024 || json.Unmarshal(data, &request) != nil ||
		request.Type != "wasm-request-v1" || len(request.Token) != 32 ||
		request.Index == nil || *request.Index < 0 || *request.Index > (len(wasm)-1)/chunkSize {
		return nil, nil
	}
	start := *request.Index * chunkSize
	return json.Marshal(struct {
		Type   string `json:"type"`
		Token  string `json:"token"`
		Index  int    `json:"index"`
		Size   int    `json:"size"`
		Digest string `json:"sha256"`
		Bytes  []byte `json:"bytes"`
	}{"wasm-chunk-v1", request.Token, *request.Index, len(wasm), digest,
		wasm[start:min(start+chunkSize, len(wasm))]})
}

func loadWasm(path string) ([]byte, error) {
	if path == "" {
		// Transport fixture exporting add(i32, i32) -> i32.
		return hex.DecodeString("0061736d0100000001070160027f7f017f030201000707010361646400000a09010700200020016a0b")
	}
	file, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer file.Close()
	wasm, err := io.ReadAll(io.LimitReader(file, maxWasmSize+1))
	if err != nil {
		return nil, err
	}
	if len(wasm) > maxWasmSize {
		return nil, errors.New("WASM must fit within 2 MiB")
	}
	if len(wasm) < 8 || string(wasm[:8]) != "\x00asm\x01\x00\x00\x00" {
		return nil, errors.New("expected a WebAssembly module")
	}
	return wasm, nil
}

const usage = "usage: ai-designer package DESTINATION | publish [flags] | serve [flags] | preview [flags]"

func run(ctx context.Context, args []string) error {
	if len(args) == 0 || args[0] == "-h" || args[0] == "--help" {
		fmt.Println(usage)
		return nil
	}
	command := args[0]
	if command == "preview" {
		return preview(ctx, args[1:])
	}
	if command == "package" {
		if len(args) != 2 {
			return errors.New("usage: ai-designer package DESTINATION")
		}
		return packageApps(args[1])
	}
	if command != "publish" && command != "serve" {
		return errors.New(usage)
	}
	flags := flag.NewFlagSet(command, flag.ContinueOnError)
	accounts := flags.String("accounts", "", "Core accounts directory")
	account := flags.Uint("account", 0, "Core account ID")
	binary := flags.String("core", "deltachat-rpc-server", "Core RPC server executable")
	var chat, designer, demo uint
	var wasmPath string
	if command == "publish" {
		flags.UintVar(&chat, "chat", 0, "Delta Chat group ID")
	} else {
		flags.UintVar(&designer, "designer", 0, "Designer message ID")
		flags.UintVar(&demo, "demo", 0, "Demo message ID")
		flags.StringVar(&wasmPath, "wasm", "", "custom WASM module")
	}
	if err := flags.Parse(args[1:]); err != nil {
		return err
	}
	if flags.NArg() != 0 || *accounts == "" || *account == 0 {
		return errors.New("provide --accounts and --account")
	}
	if command == "publish" && chat == 0 {
		return errors.New("provide the target group with --chat")
	}
	var wasm []byte
	if command == "serve" {
		if designer == 0 || demo == 0 || designer == demo {
			return errors.New("provide distinct --designer and --demo message IDs")
		}
		var err error
		wasm, err = loadWasm(wasmPath)
		if err != nil {
			return err
		}
	}
	directory, err := filepath.Abs(*accounts)
	if err != nil {
		return err
	}
	if _, err := os.Stat(filepath.Join(directory, "accounts.toml")); err != nil {
		return fmt.Errorf("open configured Core accounts directory: %w", err)
	}

	process := exec.CommandContext(ctx, *binary)
	process.Env = append(os.Environ(), "DC_ACCOUNTS_PATH="+directory)
	process.Stderr = os.Stderr
	stdin, err := process.StdinPipe()
	if err != nil {
		return err
	}
	defer stdin.Close()
	stdout, err := process.StdoutPipe()
	if err != nil {
		return err
	}
	defer stdout.Close()
	if err := process.Start(); err != nil {
		return err
	}
	defer func() {
		stdin.Close()
		process.Wait()
	}()
	c := &core{in: json.NewEncoder(stdin), out: json.NewDecoder(stdout)}
	if err := c.call(nil, "start_io", *account); err != nil {
		return err
	}
	if command == "publish" {
		return publish(c, *account, chat)
	}
	return serve(c, *account, designer, demo, wasm)
}

func main() {
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()
	err := run(ctx, os.Args[1:])
	if err != nil && !errors.Is(err, flag.ErrHelp) && ctx.Err() == nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
