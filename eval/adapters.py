"""No tools, agent wrapper, previous response ID, invisible retries or inferred token usage."""

from __future__ import annotations
import copy
import json
import os
import urllib.error
import urllib.request
import uuid
from urllib.parse import urlsplit
from experiment import BASE, InfraError, UncertainRequest, nonneg, canonical, sha


def parse_usage(raw, kind):
    if not isinstance(raw, dict):
        raise InfraError("missing native token usage")
    if kind == "responses":
        i, o = raw.get("input_tokens"), raw.get("output_tokens")
        c = (raw.get("input_tokens_details") or {}).get("cached_tokens")
        r = (raw.get("output_tokens_details") or {}).get("reasoning_tokens")
    else:
        i, o = raw.get("prompt_tokens"), raw.get("completion_tokens")
        c = (raw.get("prompt_tokens_details") or {}).get("cached_tokens")
        r = (raw.get("completion_tokens_details") or {}).get("reasoning_tokens")
    if not nonneg(i) or not nonneg(o) or i == 0:
        raise InfraError("invalid native input/output token counters")
    if raw.get("total_tokens") != i + o:
        raise InfraError("native totals disagree")
    if c is not None and (not nonneg(c) or c > i):
        raise InfraError("invalid native cache subset")
    if r is not None and (not nonneg(r) or r > o):
        raise InfraError("invalid native reasoning subset")
    return {"input": i, "output": o, "cached_input": c, "reasoning_output": r}


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *_):
        return None


class Model:
    def __init__(self, config, params, transport=None, audit=None):
        self.cfg = config
        self.p = params
        self.transport = transport or self._send
        self.audit = audit
        self.kind = config["kind"]
        self.id = config["model"]
        if self.kind not in ("responses", "vllm"):
            raise ValueError("unsupported provider")
        self.url = (
            "https://api.openai.com/v1"
            if self.kind == "responses"
            else config["base_url"].rstrip("/")
        )
        u = urlsplit(self.url)
        if self.kind == "vllm" and (
            u.scheme != "http"
            or u.hostname not in ("127.0.0.1", "localhost", "::1")
            or u.username
            or u.password
            or u.query
            or u.fragment
            or u.path != "/v1"
        ):
            raise ValueError("local vLLM must use a dedicated loopback /v1 endpoint")

    def _send(self, path, payload):
        headers = {"Content-Type": "application/json", "X-Client-Request-Id": str(uuid.uuid4())}
        if self.kind == "responses":
            key = os.environ.get("OPENAI_API_KEY")
            if not key:
                raise InfraError("OPENAI_API_KEY not supplied")
            headers["Authorization"] = "Bearer " + key
        req = urllib.request.Request(
            self.url + path, data=json.dumps(payload).encode(), headers=headers
        )
        try:
            # Avoid inherited HTTP proxies, redirects and retries; never log headers or exception bodies.
            with urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect).open(
                req, timeout=180
            ) as response:
                raw = response.read(4 * 1024 * 1024 + 1)
        except urllib.error.HTTPError as ex:
            raise UncertainRequest(
                "provider returned HTTP " + str(ex.code) + "; no automatic retry"
            ) from None
        except OSError:
            raise UncertainRequest(
                "provider transport failed; do not retry an ambiguously billed request"
            ) from None
        if len(raw) > 4 * 1024 * 1024:
            raise UncertainRequest("provider reply exceeds 4 MiB")
        try:
            return json.loads(raw)
        except (ValueError, UnicodeError):
            raise UncertainRequest("invalid provider JSON") from None

    def exchange(self, path, payload):
        if self.audit:
            self.audit("http_request", {"endpoint": path, "body": payload})
        original = self.transport(path, payload)
        if self.audit:

            def scrub(v):
                if isinstance(v, list):
                    return [scrub(x) for x in v]
                if not isinstance(v, dict):
                    return v
                if v.get("type") == "reasoning":
                    return {k: v[k] for k in ("id", "type", "status") if k in v}
                return {
                    k: scrub(x)
                    for k, x in v.items()
                    if k
                    not in (
                        "reasoning_content",
                        "reasoning",
                        "encrypted_content",
                        "reasoning_text",
                        "obfuscation",
                        "tokens",
                        "token_strs",
                    )
                }

            self.audit(
                "http_response",
                {
                    "endpoint": path,
                    "body_sha256": sha(canonical(original)),
                    "body": scrub(original),
                },
            )
        return original

    def count(self, ms):
        if self.kind == "responses":
            d = self.exchange(
                "/responses/input_tokens",
                {
                    "model": self.id,
                    "input": ms,
                    **(
                        {"reasoning": self.cfg["sampling"]["reasoning"]}
                        if "reasoning" in self.cfg.get("sampling", {})
                        else {}
                    ),
                },
            )
            n = d.get("input_tokens")
        else:
            # vLLM's /tokenize endpoint accepts a chat request and applies its own template.
            # Configure base_url http://127.0.0.1:<port>/v1; /v1/../tokenize is normalized explicitly.
            original = self.url
            self.url = self.url.removesuffix("/v1")
            try:
                d = self.exchange(
                    "/tokenize", {"model": self.id, "messages": ms, "add_generation_prompt": True}
                )
            finally:
                self.url = original
            n = d.get("count")
        if not nonneg(n) or not n:
            raise InfraError("native count endpoint did not supply a positive count")
        return n

    def complete(self, ms):
        cap = self.p["max_output"]
        marginal = 0
        predicted = self.count(ms)
        if predicted > self.p["max_input"]:
            raise InfraError(
                "input cap reached before generation; revise design rather than dropping cell"
            )
        if ms[0]["content"] != BASE:
            stripped = copy.deepcopy(ms)
            stripped[0]["content"] = BASE
            marginal = predicted - self.count(stripped)
            if not 0 <= marginal <= predicted:
                raise InfraError("invalid paired native spec count")
        if self.kind == "responses":
            body = {
                "model": self.id,
                "input": ms,
                "max_output_tokens": cap,
                "store": False,
                **self.cfg.get("sampling", {}),
            }
            resp = self.exchange("/responses", body)
            if resp.get("status") not in ("completed", "incomplete"):
                raise UncertainRequest("frontier did not complete normally")
            parts = [
                v
                for item in resp.get("output", [])
                if item.get("type") == "message"
                for v in item.get("content", [])
            ]
            source = "".join(x.get("text", "") for x in parts if x.get("type") == "output_text")
            reason = (resp.get("incomplete_details") or {}).get("reason")
            finish = (
                "length"
                if reason == "max_output_tokens"
                else "refusal"
                if not source or reason
                else "stop"
            )
        else:
            body = {
                "model": self.id,
                "messages": ms,
                "max_tokens": cap,
                "n": 1,
                "stream": False,
                **self.cfg.get("sampling", {}),
            }
            resp = self.exchange("/chat/completions", body)
            choices = resp.get("choices", [])
            if len(choices) != 1:
                raise UncertainRequest("expected a single completion")
            finish = choices[0].get("finish_reason")
            source = choices[0].get("message", {}).get("content") or ""
            if finish not in ("stop", "length", "content_filter"):
                raise UncertainRequest("unknown local finish reason")
        if resp.get("model") != self.id or not resp.get("id"):
            raise UncertainRequest("returned model or response ID does not match enrollment")
        use = parse_usage(resp.get("usage"), self.kind)
        if use["cached_input"] is None:
            raise UncertainRequest(
                "primary study requires explicitly reported cached input, including zero; calibrate the serving endpoint"
            )
        if use["input"] != predicted or use["output"] > cap:
            raise UncertainRequest(
                "actual usage differs from preregistered native count or exceeds cap"
            )
        if not isinstance(source, str):
            raise UncertainRequest("unexpected content shape")
        return {
            "text": source,
            "finish": finish,
            "model": resp["model"],
            "response_id": resp["id"],
            "usage": use,
            "native_usage": resp["usage"],
            "spec_marginal": marginal,
            "native_input_count": predicted,
            "settings": self.cfg.get("sampling", {}),
            "fingerprint": resp.get("system_fingerprint"),
        }
