package main

import (
	"context"
	"crypto/sha256"
	"errors"
	"flag"
	"fmt"
	"io"
	"net"
	"net/http"
	"strconv"
	"time"
)

func preview(ctx context.Context, args []string) error {
	flags := flag.NewFlagSet("preview", flag.ContinueOnError)
	role := flags.String("app", "designer", "designer or demo")
	port := flags.Uint("port", 0, "local HTTP port")
	wasmPath := flags.String("wasm", "", "custom WASM module")
	if err := flags.Parse(args); err != nil {
		return err
	}
	if flags.NArg() != 0 || (*role != "designer" && *role != "demo") {
		return errors.New("use --app designer or --app demo")
	}
	if *port == 0 {
		*port = 8765
		if *role == "demo" {
			*port = 8766
		}
	}
	wasm, err := loadWasm(*wasmPath)
	if err != nil {
		return err
	}
	digest := fmt.Sprintf("%x", sha256.Sum256(wasm))
	mux := http.NewServeMux()
	routes := map[string]string{
		"/":          "web/" + *role + ".html",
		"/app.js":    "web/app.js",
		"/webxdc.js": "web/preview-webxdc.js",
	}
	if *role == "designer" {
		for _, asset := range []string{"designer.js", "designer.css"} {
			routes["/"+asset] = "web/generated/" + asset
		}
	}
	for route, file := range routes {
		content, err := web.ReadFile(file)
		if err != nil {
			return err
		}
		mux.HandleFunc("GET "+route, func(w http.ResponseWriter, r *http.Request) {
			if r.URL.Path != route {
				http.NotFound(w, r)
				return
			}
			contentType := "text/javascript; charset=utf-8"
			if route == "/" {
				contentType = "text/html; charset=utf-8"
			} else if route == "/designer.css" {
				contentType = "text/css; charset=utf-8"
			}
			w.Header().Set("Content-Type", contentType)
			w.Write(content)
		})
	}
	mux.HandleFunc("POST /realtime", func(w http.ResponseWriter, r *http.Request) {
		data, err := io.ReadAll(http.MaxBytesReader(w, r.Body, 1024))
		if err != nil {
			http.Error(w, "Invalid request body", http.StatusBadRequest)
			return
		}
		response, err := chunkResponse(data, wasm, digest)
		if err != nil {
			http.Error(w, "Could not encode response", http.StatusInternalServerError)
			return
		}
		if response == nil {
			http.Error(w, "Invalid WASM request", http.StatusBadRequest)
			return
		}
		w.Header().Set("Content-Type", "application/json")
		w.Write(response)
	})
	listener, err := net.Listen("tcp4", "127.0.0.1:"+strconv.FormatUint(uint64(*port), 10))
	if err != nil {
		return err
	}
	fmt.Printf("%s preview running at http://%s\n", *role, listener.Addr())
	server := http.Server{Handler: mux, ReadHeaderTimeout: 5 * time.Second, ReadTimeout: 5 * time.Second}
	stop := context.AfterFunc(ctx, func() { server.Close() })
	defer stop()
	return server.Serve(listener)
}
