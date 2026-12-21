"""DesktopCat's fixed launcher, invoked with an approved in-memory source."""
import json
import sys

config = json.load(sys.stdin)
source = compile(config.pop("source"), "main.py", "exec")
scope = {"__file__": "main.py", "__name__": "main" if config else "__main__"}
if not config:
    exec(source, scope)
    raise SystemExit

from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class API(BaseHTTPRequestHandler):
    timeout = 10

    def log_message(self, *_):
        pass

    def reply(self, status, result, mime="application/json"):
        if mime == "application/json":
            result = json.dumps(result, allow_nan=False)
        body = result.encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", mime + "; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.headers.get("Host") != host or self.path not in config["pages"]:
            return self.reply(404, {})
        self.reply(200, config["pages"][self.path], "text/html" if self.path == "/" else "text/javascript")

    def do_POST(self):
        if (self.path != "/api" or self.headers.get("Host") != host
                or self.headers.get("Origin") != "http://" + host
                or self.headers.get("X-DesktopCat") != config["key"]
                or self.headers.get_content_type() != "application/json"):
            return self.reply(403, {})
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= 65536:
                return self.reply(413, {"error": "1–65536 bytes"})
            data = json.loads(self.rfile.read(length))
            if not isinstance(data, dict):
                raise ValueError
        except ValueError:
            return self.reply(400, {"error": "JSON object required"})
        try:
            result = scope["handle"](data)
            if not isinstance(result, dict):
                raise TypeError("handle(data) must return dict")
            self.reply(200, result)
        except Exception as error:
            self.reply(500, {"error": str(error)[:1024]})


with ThreadingHTTPServer(("127.0.0.1", 0), API) as server:
    host = "127.0.0.1:" + str(server.server_port)
    print(server.server_port, flush=True)
    exec(source, scope)
    if not callable(scope.get("handle")):
        raise TypeError("main.py must define handle(data)")
    server.serve_forever()
