"""Regressions for wallpaper restore (migration), offline chat and updates."""
import json
import tempfile
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import MagicMock, patch


import chat
import migrate_legacy as wallpaper
from main import Buddy


class Settings:
    def __init__(self, values=None):
        self.values = dict(values or {})

    def get(self, key, default=None):
        return self.values.get(key, default)

    def set(self, key, value):
        self.values[key] = value

    def save(self):
        pass






def test_restore_without_owned_wallpaper_changes_nothing():
    with patch('migrate_legacy.subprocess.run') as run, patch('migrate_legacy.restore_windows_wallpaper') as restore:
        assert wallpaper.restore_original_wallpaper(Settings()) is True
    run.assert_not_called()
    restore.assert_not_called()


def _layout(path, monitor=1):
    return {'LivelyScreen': {'Index': monitor, 'IsPrimary': monitor == 1}, 'LivelyInfoPath': str(path)}






def test_restore_leaves_manually_selected_wallpaper_alone():
    with tempfile.TemporaryDirectory() as td:
        root = Path(td)
        (root / 'WallpaperLayout.json').write_text(json.dumps([_layout(root / 'other-room')]))
        cfg = Settings({'lively.active': True, 'lively.room_path': str(root / 'our-room'), 'lively.monitor': 1})
        with patch('migrate_legacy.get_lively_data_dir', return_value=root), \
             patch('migrate_legacy.subprocess.run') as run, \
             patch('migrate_legacy.restore_windows_wallpaper') as restore:
            assert wallpaper.restore_original_wallpaper(cfg)
        run.assert_not_called()
        restore.assert_not_called()
        assert not cfg.get('lively.active')


def test_failed_static_restore_can_be_retried_after_room_is_closed():
    with tempfile.TemporaryDirectory() as td:
        root = Path(td)
        room = root / 'our-room'
        (root / 'WallpaperLayout.json').write_text(json.dumps([_layout(room)]))
        cfg = Settings({'lively.active': True, 'lively.room_path': str(room),
                        'lively.monitor': 1, 'lively.prev_wallpaper': 'original.jpg'})

        def close(*args, **kwargs):
            (root / 'WallpaperLayout.json').write_text('[]')
            return True

        with patch('migrate_legacy.get_lively_data_dir', return_value=root), \
             patch('migrate_legacy.close_lively_wallpaper', side_effect=close), \
             patch('migrate_legacy.restore_windows_wallpaper', side_effect=[False, True]) as restore:
            assert not wallpaper.restore_original_wallpaper(cfg)
            assert cfg.get('lively.prev_wallpaper') == 'original.jpg'
            assert wallpaper.restore_original_wallpaper(cfg)
        assert restore.call_count == 2
        assert not cfg.get('lively.active')


def test_disabled_ai_chat_stays_offline():
    worker = chat.ChatWorker('Hallo', {'name': 'Kylie', 'sound': 'Miau~'}, 'Boss', [], use_ai=False)
    got = []
    worker.answered.connect(lambda reply, online: got.append((reply, online)))
    with patch('gemini.has_key', return_value=True), patch('gemini.ask') as ask:
        worker.run()
    ask.assert_not_called()
    assert got and got[0][1] is False and got[0][0]


def test_hidden_reminder_does_not_cancel_update_reply_while_typing():
    buddy = SimpleNamespace(_awaiting_update_reply=True, input=MagicMock())
    buddy.input.isVisible.return_value = True
    Buddy._say(buddy, 'Trink etwas Wasser')
    assert buddy._awaiting_update_reply


def test_manual_update_check_refreshes_a_previously_offered_release():
    buddy = _update_buddy()
    buddy._update_worker = None
    buddy._offer_update = MagicMock()
    buddy._on_update_checked = MagicMock()
    with patch('main.CheckUpdateWorker') as worker:
        Buddy._check_update(buddy, manual=True)
    worker.assert_called_once_with(manual=True)
    worker.return_value.start.assert_called_once()




def test_disabled_ai_keeps_onboarding_answers_local():
    from onboarding import OnboardingDialog
    dialog = SimpleNamespace(_is_waiting=False, cfg=Settings({'ai.enabled': False}),
        _add_user_bubble=MagicMock(), avatar=MagicMock(), flow=MagicMock(),
        _clear_input_area=MagicMock(), _show_typing=MagicMock(),
        _render_current_step=MagicMock(), _reap_threads=MagicMock(), _threads=set())
    dialog.flow.current_step.return_value = 3
    dialog.flow.submit_answer.return_value = True
    dialog.flow.is_done.return_value = False
    with patch('gemini.has_key', return_value=True), patch('onboarding.OnboardingReactionWorker') as worker, \
         patch('onboarding.QTimer.singleShot'):
        OnboardingDialog._handle_answer(dialog, 'My name')
    worker.assert_not_called()


def test_update_bubble_click_only_opens_reply():
    buddy = SimpleNamespace(_pending_update={'version': '9.0.0'}, chat_busy=False,
                            open_input=MagicMock(), _start_update_download=MagicMock())
    Buddy._on_bubble_clicked(buddy)
    buddy._start_update_download.assert_not_called()
    buddy.open_input.assert_called_once_with(reply_mode=True)


def _update_buddy():
    return SimpleNamespace(_pending_update={'version': '9.0.0'}, _awaiting_update_reply=True,
        _download_worker=None, _mochi_asked_question=False,
        input=MagicMock(), chat_busy=False,
        _start_update_download=MagicMock(), _defer_update=MagicMock(), _say=MagicMock(), cfg=Settings(),
        _update_tray_menu=MagicMock(), char_info=lambda: {'name': 'Kylie'},
        user_name=lambda: 'Boss', pet=MagicMock())


def test_yes_installs_only_offered_update_and_clears_reply_state():
    buddy = _update_buddy()
    Buddy._on_submit(buddy, 'ja')
    buddy._start_update_download.assert_called_once()
    assert not buddy._awaiting_update_reply


def test_later_does_not_install_and_defers_reminder():
    buddy = _update_buddy()
    Buddy._on_submit(buddy, 'später')
    buddy._start_update_download.assert_not_called()
    assert not buddy._awaiting_update_reply
    buddy._defer_update.assert_called_once()


def test_unrelated_message_cannot_leave_stale_update_consent():
    buddy = _update_buddy()
    buddy._chat_history = []
    with patch('chat.ChatWorker'):
        Buddy._on_submit(buddy, 'Hallo Kylie')
    assert not buddy._awaiting_update_reply
