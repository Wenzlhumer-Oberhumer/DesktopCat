# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Tests fuer gemini.py: Fehler-Mapping, Modell-Fallback, Bild-Anhang (HTTP gemockt)."""
from unittest.mock import MagicMock, patch

import gemini
from gemini import LLMError
from tests.test_v307_fixes import Settings


def _resp(status, body):
    r = MagicMock(status_code=status, ok=200 <= status < 300, text=str(body), reason="x")
    r.json.return_value = body
    return r


def _ask(*responses, **kw):
    with patch("gemini.requests.post", side_effect=list(responses)) as post:
        try:
            return gemini.ask("Hallo", key="AIzaTest", **kw), post
        except LLMError as exc:
            return exc, post


def test_no_key_raises_without_http():
    with patch("gemini.get_key", return_value=""), patch("gemini.requests.post") as post:
        try:
            gemini.ask("Hallo")
            assert False
        except LLMError as exc:
            assert "Key" in str(exc)
        post.assert_not_called()


def test_success_returns_text_and_skips_thoughts():
    body = {"candidates": [{"content": {"parts": [{"text": "geheim", "thought": True}, {"text": "Miau!"}]}}]}
    res, post = _ask(_resp(200, body))
    assert res == "Miau!"
    assert post.call_args.kwargs["headers"] == {"x-goog-api-key": "AIzaTest"}


def test_invalid_key_message():
    res, _ = _ask(_resp(400, {"error": {"status": "INVALID_ARGUMENT", "message": "API key not valid. Please pass a valid API key."}}))
    assert isinstance(res, LLMError) and "API-Key" in str(res)


def test_quota_blocks_for_the_day_and_never_tries_a_second_model():
    cfg = Settings()
    quota = {"error": {"status": "RESOURCE_EXHAUSTED", "message": "Quota exceeded"}}
    gemini.set_budget_config(cfg)
    try:
        res, post = _ask(_resp(429, quota), _resp(429, quota))
        assert isinstance(res, LLMError) and "Kontingent" in str(res)
        assert post.call_count == 1
        assert cfg.get("daily.gemini_blocked") == gemini._today()
        res, post = _ask(_resp(200, {}))                  # gesperrt: gar keine HTTP-Anfrage mehr
        assert isinstance(res, LLMError)
        post.assert_not_called()
        with patch("gemini._today", return_value="2999-01-01"):   # morgen geht es wieder
            assert gemini.budget_left() == gemini.DAILY_LIMIT
    finally:
        gemini.set_budget_config(None)

def test_forbidden_blocks_the_day_without_retry_and_is_not_invalid_key():
    cfg = Settings()
    gemini.set_budget_config(cfg)
    try:
        res, post = _ask(_resp(403, {"error": {"status": "PERMISSION_DENIED", "message": "not allowed on free tier"}}))
        assert isinstance(res, LLMError) and "API-Key" not in str(res)
        assert post.call_count == 1 and cfg.get("daily.gemini_blocked") == gemini._today()
    finally:
        gemini.set_budget_config(None)


def test_daily_budget_counts_requests_and_stops_at_the_limit():
    cfg = Settings()
    ok = _resp(200, {"candidates": [{"content": {"parts": [{"text": "OK"}]}}]})
    gemini.set_budget_config(cfg)
    try:
        for _ in range(gemini.DAILY_LIMIT):
            assert _ask(ok)[0] == "OK"
        res, post = _ask(ok)
        assert isinstance(res, LLMError)
        post.assert_not_called()
        assert gemini.budget_left() == 0
    finally:
        gemini.set_budget_config(None)

def test_requests_minimal_thinking():
    ok = _resp(200, {"candidates": [{"content": {"parts": [{"text": "OK"}]}}]})
    _, post = _ask(ok)
    assert post.call_args.kwargs["json"]["generationConfig"]["thinkingConfig"] == {"thinkingLevel": "minimal"}


def test_single_model_only_and_no_cascade_on_404():
    res, post = _ask(_resp(404, {"error": {"message": "model not found"}}), _resp(200, {}), model="gibts-nicht")
    assert isinstance(res, LLMError)
    assert post.call_count == 1 and "gibts-nicht" in post.call_args.args[0]

def test_image_is_attached_inline():
    ok = _resp(200, {"candidates": [{"content": {"parts": [{"text": "Schick!"}]}}]})
    res, post = _ask(ok, image_b64="QUJD")
    parts = post.call_args.kwargs["json"]["contents"][0]["parts"]
    assert parts[1] == {"inlineData": {"mimeType": "image/png", "data": "QUJD"}}


def test_response_mentioning_key_words_is_returned_normally():
    body = {"candidates": [{"content": {"parts": [{"text": '{"say": "Login, Auth und API-Key sind ok"}'}]}}]}
    res, _ = _ask(_resp(200, body))
    assert "Login" in res


def test_validate_key_uses_model_list_and_maps_errors():
    with patch("gemini.requests.get", return_value=_resp(200, {"models": []})) as get:
        gemini.validate_key(" AIzaTest ")
    assert get.call_args.args[0].endswith("/v1beta/models")
    assert get.call_args.kwargs["headers"] == {"x-goog-api-key": "AIzaTest"}
    with patch("gemini.requests.get", return_value=_resp(400, {"error": {"message": "API key not valid."}})):
        try:
            gemini.validate_key("AIzaFalsch")
            assert False
        except LLMError as exc:
            assert "API-Key" in str(exc)
