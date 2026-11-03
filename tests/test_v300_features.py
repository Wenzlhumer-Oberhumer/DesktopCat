# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Unit-Tests fuer Desktop Cat v3.0.0 Features, soweit in 5.x erhalten:
1. Prozeduraler Lip-Sync & Mundbewegung in Sprites und PetWindow
2. Gemini Auth Manager (eigener API-Key)
3. Multimodale Gemini Audio-Payload (ask_audio)
"""
from __future__ import annotations

import base64
import os
import tempfile
import unittest
from unittest.mock import patch

import auth_manager
import gemini
import pet_sprites






class TestLipSyncMouthMovement(unittest.TestCase):
    """Prüft prozedurale Mundbewegungen bei aktiviertem Lip-Sync."""

    def test_idle_without_speaking_is_default_mouth(self):
        ctx = pet_sprites.PoseContext(key="idle", t=1.0, age=1.0, speaking=False)
        pose = pet_sprites.compute_pose(ctx)
        self.assertEqual(pose.mouth, "w")

    def test_lip_sync_animates_mouth_cycle(self):
        observed_mouths = set()
        for i in range(25):
            t = i * 0.04
            ctx = pet_sprites.PoseContext(key="idle", t=t, age=t, speaking=True)
            pose = pet_sprites.compute_pose(ctx)
            observed_mouths.add(pose.mouth)

        # Sollte zwischen 'w', 'smile' und 'o' wechseln
        self.assertTrue(len(observed_mouths) >= 2)
        self.assertTrue("smile" in observed_mouths or "o" in observed_mouths)


class TestAuthManager(unittest.TestCase):
    """Nur noch API-Key (OAuth entfernt: privates Google-Abo schaltet die Gemini-API nicht frei)."""

    def setUp(self):
        self.auth = auth_manager.AuthManager()

    def test_no_oauth_api_left(self):
        for name in ("build_oauth_url", "start_oauth_flow_async", "get_oauth_data", "is_oauth_configured"):
            self.assertFalse(hasattr(self.auth, name), name)

    def test_get_auth_headers_with_api_key(self):
        with patch.object(self.auth, "get_api_key", return_value="AIzaSyTestKey123"):
            self.assertEqual(self.auth.get_auth_headers(), {"x-goog-api-key": "AIzaSyTestKey123"})
            self.assertEqual(self.auth.get_auth_mode(), "apikey")
        with patch.object(self.auth, "get_api_key", return_value=""):
            self.assertEqual(self.auth.get_auth_headers(), {})
            self.assertFalse(self.auth.has_auth())


class TestGeminiAudioPayload(unittest.TestCase):
    """Prüft die multimodale Vorbereitung von Audio-Daten in gemini.ask_audio."""

    @patch("gemini.ask")
    def test_ask_audio_sends_wav_payload(self, mock_ask):
        mock_ask.return_value = "Hallo, ich habe dich gehört!"
        fake_wav = b"RIFF\x24\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x40\x1f\x00\x00"

        with tempfile.NamedTemporaryFile(suffix=".wav", delete=False) as f:
            f.write(fake_wav)
            tmp_path = f.name

        try:
            res = gemini.ask_audio(tmp_path, prompt="TestPrompt")
            self.assertEqual(res, "Hallo, ich habe dich gehört!")
            mock_ask.assert_called_once()
            _, kwargs = mock_ask.call_args
            self.assertEqual(kwargs.get("audio_mime"), "audio/wav")
            # Base64 muss mit dem erzeugten Fake-WAV übereinstimmen
            expected_b64 = base64.b64encode(fake_wav).decode("ascii")
            self.assertEqual(kwargs.get("audio_b64"), expected_b64)
        finally:
            if os.path.exists(tmp_path):
                os.remove(tmp_path)




# Standalone runner functions for run_tests.py




def test_lip_sync_mouth_movement_flow():
    t = TestLipSyncMouthMovement()
    t.test_idle_without_speaking_is_default_mouth()
    t.test_lip_sync_animates_mouth_cycle()


def test_dual_auth_manager_flow():
    t = TestAuthManager()
    t.setUp()
    t.test_no_oauth_api_left()
    t.test_get_auth_headers_with_api_key()


def test_gemini_audio_payload_flow():
    t = TestGeminiAudioPayload()
    t.test_ask_audio_sends_wav_payload()




if __name__ == "__main__":
    unittest.main()
