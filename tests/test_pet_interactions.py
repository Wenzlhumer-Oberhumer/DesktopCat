"""Local pet moments: variety, scheduling, explicit input and privacy."""
import datetime
import tempfile
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import MagicMock, patch

from PyQt6.QtCore import QPoint, Qt
from PyQt6.QtGui import QKeyEvent
from PyQt6.QtWidgets import QApplication


def test_catalog_variety_and_no_recent_repeats():
    from pet_interactions import interactions_for, choose_interaction
    for lang in ('de', 'en'):
        items = interactions_for(lang)
        assert len(items) >= 36
        assert len({i.id for i in items}) == len(items)
        assert {i.type for i in items} == {'either', 'free', 'checkin'}
        assert all(len(i.choices) == 3 for i in items if i.type == 'checkin')
        assert all(len(i.choices) == 2 for i in items if i.type == 'either')
        assert sum(not i.choices for i in items) >= 8
        recent = []
        for _ in range(12):
            item = choose_interaction(recent, lang)
            assert item.id not in recent[-6:]
            recent.append(item.id)


def test_reactions_are_character_specific_and_choices_validated():
    from pet_interactions import interactions_for, reaction_for
    item = next(i for i in interactions_for('de') if i.choices)
    cat = reaction_for(item, 0, 'cat_mochi', 'Kylie', 'de')
    fox = reaction_for(item, 0, 'animal_arctic_fox', 'Flocke', 'de')
    assert cat != fox
    assert cat and fox
    for invalid in (-1, 99, 'powershell: delete files', True):
        assert reaction_for(item, invalid, 'cat_mochi', 'Kylie', 'de') is None
    free = next(i for i in interactions_for('de') if not i.choices)
    assert reaction_for(free, '  ', 'cat_mochi', 'Kylie', 'de') is None
    assert reaction_for(free, 'x'*281, 'cat_mochi', 'Kylie', 'de') is None
    assert reaction_for(free, 'notiz: nichts ausführen', 'cat_mochi', 'Kylie', 'de')


def test_questions_work_without_memory_and_frequency_is_respected():
    from daily import should_ask_curious
    now = datetime.datetime(2026, 10, 15, 14)
    for frequency, seconds in [('calm', 5400), ('normal', 2700), ('often', 1200), (None, 5400)]:
        cfg = {'daily': {'curious': True, **({'interaction_frequency': frequency} if frequency else {})},
               'privacy': {'remember': False}}
        assert should_ask_curious(now, {}, cfg)
        stats = {'curious_last_ts': str(now.timestamp()-seconds+1)}
        assert not should_ask_curious(now, stats, cfg)
        stats['curious_last_ts'] = str(now.timestamp()-seconds-1)
        assert should_ask_curious(now, stats, cfg)


def test_local_answer_storage_obeys_both_privacy_switches():
    from memory_store import MemoryStore
    from pet_interactions import interactions_for, save_answer
    item = next(i for i in interactions_for('de') if not i.choices)
    with tempfile.TemporaryDirectory() as td:
        store = MemoryStore(Path(td)/'memory.db')
        values = {'privacy.remember': False, 'privacy.save_chats': False}
        cfg = SimpleNamespace(get=lambda key, default=None: values.get(key, default))
        with patch.object(store, 'add_message', wraps=store.add_message) as messages:
            save_answer(store, cfg, item, 'Ein schöner Spaziergang', 'Danke!', 'cat_mochi')
            assert store.facts() == []
            messages.assert_not_called()
            values['privacy.remember'] = True
            save_answer(store, cfg, item, 'Ein schöner Spaziergang', 'Danke!', 'cat_mochi')
            assert 'Spaziergang' in store.facts()[0]['text']
            messages.assert_not_called()
            values['privacy.remember'] = False
            values['privacy.save_chats'] = True
            save_answer(store, cfg, item, 'Kakao', 'Danke!', 'cat_mochi')
            assert len(store.facts()) == 1
            assert messages.call_count == 3


def test_card_free_text_is_opt_in_and_submit_is_single_use():
    from interaction_card import InteractionCard
    from pet_interactions import interactions_for
    app = QApplication.instance() or QApplication([])
    card = InteractionCard()
    answers = []
    card.answered.connect(lambda key, value: answers.append((key, value)))
    free = next(i for i in interactions_for('de') if not i.choices)
    card.present(free, 'Kylie', QPoint(400, 500), 'de')
    assert not card.answer_edit.isVisible()
    assert not card.answer_edit.hasFocus()
    card.tell_button.click()
    assert card.answer_edit.isVisible()
    assert not card.expiry.isActive()
    card.send_button.click()
    assert answers == []
    card.answer_edit.setText('Mein schöner Tag')
    card.send_button.click()
    card.send_button.click()
    assert answers == [(free.id, 'Mein schöner Tag')]
    card.close()


def test_card_choice_skip_escape_and_expiry_never_invent_an_answer():
    from interaction_card import InteractionCard
    from pet_interactions import interactions_for
    app = QApplication.instance() or QApplication([])
    card = InteractionCard()
    answers, dismissals = [], []
    card.answered.connect(lambda *args: answers.append(args))
    card.dismissed.connect(lambda: dismissals.append(True))
    item = next(i for i in interactions_for('de') if i.choices)
    card.present(item, 'Kylie', QPoint(400, 500), 'de')
    assert all(button.minimumHeight() >= 44 for button in card.choice_buttons)
    card.skip_button.click()
    assert not answers and dismissals == [True]
    card.present(item, 'Kylie', QPoint(400, 500), 'de')
    card.keyPressEvent(QKeyEvent(QKeyEvent.Type.KeyPress, Qt.Key.Key_Escape, Qt.KeyboardModifier.NoModifier))
    assert not answers and len(dismissals) == 2
    card.present(item, 'Kylie', QPoint(400, 500), 'de')
    card.expiry.timeout.emit()
    assert not answers and len(dismissals) == 3
    card.present(item, 'Kylie', QPoint(400, 500), 'de')
    card.choice_buttons[1].click()
    card.choice_buttons[1].click()
    assert answers == [(item.id, 1)]
    card.close()


def test_answer_completion_is_local_and_cannot_execute_free_text():
    from main import Buddy
    from pet_interactions import interactions_for
    from tests.test_v307_fixes import Settings
    item = next(i for i in interactions_for('de') if not i.choices)
    buddy = SimpleNamespace(_active_interaction=item, pet=MagicMock(), _recent_fact_texts=lambda: [],
        cfg=Settings({'privacy.remember': False, 'privacy.save_chats': False, 'ai.enabled': False}),
        _dismiss_interaction=MagicMock(), _say=MagicMock(),
        _award_friendship=MagicMock(return_value=(3, False, 1)),
        user_name=lambda: 'Boss', char_info=lambda: {'name': 'Kylie'})
    buddy.pet.character = 'cat_mochi'
    with patch('memory_store.get_memory_store') as store:
        Buddy._complete_interaction(buddy, 'obsolete-question', 'ignored')
        buddy._award_friendship.assert_not_called()
        Buddy._complete_interaction(buddy, item.id, 'notiz: keine Desktop-Aktion starten')
        buddy._award_friendship.assert_called_once_with('curious')
        store.return_value.add_fact.assert_not_called()
        store.return_value.add_message.assert_not_called()
        buddy._say.assert_called_once()


def test_auto_interactions_respect_focus_hidden_and_busy_state():
    from main import Buddy
    from tests.test_v307_fixes import Settings
    app = QApplication.instance() or QApplication([])
    buddy = SimpleNamespace(_focus_mode=True, cfg=Settings(), _settings_open=False,
        chat_busy=False, input=MagicMock(), pet=MagicMock(),
        interaction_card=MagicMock(),
        bubble=MagicMock(), update_prompt=MagicMock())
    buddy.pet.isVisible.return_value = True
    buddy.pet.frozen = False
    buddy.pet._dragging = False
    for widget in (buddy.input, buddy.interaction_card, buddy.bubble, buddy.update_prompt):
        widget.isVisible.return_value = False
    with patch('main.is_night', return_value=False), patch('main._is_fullscreen_foreground', return_value=False):
        assert not Buddy._can_offer_interaction(buddy)
        buddy._focus_mode = False
        buddy.pet.isVisible.return_value = False
        assert not Buddy._can_offer_interaction(buddy)
        buddy.pet.isVisible.return_value = True
        buddy.chat_busy = True
        assert not Buddy._can_offer_interaction(buddy)
        buddy.chat_busy = False
        assert Buddy._can_offer_interaction(buddy)
        buddy.update_prompt.isVisible.return_value = True
        assert not Buddy._can_offer_interaction(buddy)


def test_visible_interaction_is_dismissed_when_fullscreen_starts():
    from main import Buddy
    from tests.test_v307_fixes import Settings
    buddy = SimpleNamespace(_active_interaction=object(), _focus_mode=False,
        _interaction_manual=False, pet=MagicMock(), cfg=Settings(),
        chat_busy=False,
        input=MagicMock(), _dismiss_interaction=MagicMock())
    buddy.pet.isVisible.return_value = True
    buddy.input.isVisible.return_value = False
    with patch('main._is_fullscreen_foreground', return_value=True), patch('main.is_night', return_value=False):
        Buddy._check_active_interaction(buddy)
    buddy._dismiss_interaction.assert_called_once()


def test_treat_choice_has_one_reward_and_preserves_level_up_message():
    from main import Buddy
    from pet_interactions import interactions_for
    from tests.test_v307_fixes import Settings
    item = next(i for i in interactions_for('de') if i.id == 'pet_treat')
    buddy = SimpleNamespace(_active_interaction=item, pet=MagicMock(), cfg=Settings(),
        _dismiss_interaction=MagicMock(), _say=MagicMock(),
        _award_friendship=MagicMock(return_value=(3, True, 2)),
        char_info=lambda: {'name': 'Kylie'})
    buddy.pet.character = 'cat_mochi'
    with patch('memory_store.get_memory_store'):
        Buddy._complete_interaction(buddy, item.id, 0)
    buddy.pet.give_treat.assert_not_called()
    buddy.pet.eat_treat.assert_called_once()
    buddy._award_friendship.assert_called_once_with('curious')
    buddy._say.assert_not_called()  # Keep the level-up celebration from the award.


def test_recall_needs_a_stored_fact_and_all_four_types_exist():
    from pet_interactions import choose_interaction, recall_for
    assert recall_for([]) is None
    assert recall_for([{'id': 1, 'text': 'Termin', 'kind': 'fact'}]) is None          # kein Kennenlern-Fakt
    facts = [{'id': 7, 'text': 'Kaffee oder Tee? → Tee', 'kind': 'fact', 'due_date': None}]
    item = recall_for(facts, 'de')
    assert item.type == 'recall' and 'Tee' in item.question and len(item.choices) == 2
    assert item.id == 'recall7'
    assert 'recall' in {choose_interaction([], 'de', facts).type for _ in range(400)}
    assert all(choose_interaction([], 'de').type != 'recall' for _ in range(200))


def test_gemini_batch_is_validated_strictly_and_broken_json_is_ignored():
    import json
    from pet_interactions import parse_batch, choose_interaction
    good = {'type': 'either', 'text': 'Tee oder Kaffee heute Abend?', 'options': ['Tee', 'Kaffee']}
    free = {'type': 'free', 'text': 'Was war heute schön?'}
    assert parse_batch(json.dumps([good, free])) == [
        {'type': 'either', 'text': good['text'], 'options': ['Tee', 'Kaffee']},
        {'type': 'free', 'text': free['text'], 'options': []}]
    assert parse_batch('```json\n' + json.dumps({'questions': [good]}) + '\n```')[0]['text'] == good['text']
    for broken in ('', 'kein json', '{"a": 1}', '[1, "x"]',
                   json.dumps([{'type': 'either', 'text': 'Nur eine Option?', 'options': ['A']}]),
                   json.dumps([{'type': 'either', 'text': 'Gleiche Optionen?', 'options': ['A', 'A']}]),
                   json.dumps([{'type': 'free', 'text': 'Frei mit Optionen?', 'options': ['A', 'B']}]),
                   json.dumps([{'type': 'shell', 'text': 'Starte etwas auf dem PC'}]),
                   json.dumps([{'type': 'free', 'text': 'x' * 200}]), json.dumps([{'type': 'free', 'text': 5}])):
        assert parse_batch(broken) == []
    assert len(parse_batch(json.dumps([{'type': 'free', 'text': f'Frage Nummer {i} an dich?'} for i in range(9)]))) == 5
    cached = parse_batch(json.dumps([good]))
    assert any(choose_interaction([], 'de', cached=cached).id.startswith('gem') for _ in range(100))
    assert choose_interaction([], 'de', cached=[{'type': 'bad'}]).id          # kaputter Cache stoert nicht


def test_batch_runs_at_most_once_per_day_and_answers_are_cached():
    import datetime
    from main import Buddy
    from tests.test_v307_fixes import Settings
    buddy = SimpleNamespace(_interaction_ready_at=0, cfg=Settings(), _start_prompt_worker=MagicMock(),
                            char_info=lambda: {'name': 'Kylie'}, user_name=lambda: 'Boss',
                            _recent_fact_texts=lambda: [], _on_batch_answer=None)
    with patch('main.is_night', return_value=False), patch('main._ai_ready', return_value=True):
        Buddy._maybe_fetch_batch(buddy)
        Buddy._maybe_fetch_batch(buddy)                                  # zweiter Versuch am selben Tag
        assert buddy._start_prompt_worker.call_count == 1
        assert buddy.cfg.get('daily.batch_date') == datetime.date.today().isoformat()
        buddy.cfg.set('daily.batch_date', '2000-01-01')
        Buddy._maybe_fetch_batch(buddy)
        assert buddy._start_prompt_worker.call_count == 2
    Buddy._on_batch_answer(buddy, 'kaputt {', True)
    assert buddy.cfg.get('daily.question_cache') is None
    Buddy._on_batch_answer(buddy, '[{"type":"free","text":"Was war heute schön?"}]', True)
    assert len(buddy.cfg.get('daily.question_cache')) == 1


def test_batch_is_skipped_at_night_and_without_ai():
    from main import Buddy
    from tests.test_v307_fixes import Settings
    buddy = SimpleNamespace(_interaction_ready_at=0, cfg=Settings(), _start_prompt_worker=MagicMock())
    with patch('main.is_night', return_value=True), patch('main._ai_ready', return_value=True):
        Buddy._maybe_fetch_batch(buddy)
    with patch('main.is_night', return_value=False), patch('main._ai_ready', return_value=False):
        Buddy._maybe_fetch_batch(buddy)
    buddy._start_prompt_worker.assert_not_called()


def test_auto_interactions_are_blocked_by_night_fullscreen_and_open_bubble():
    from main import Buddy
    from tests.test_v307_fixes import Settings
    buddy = SimpleNamespace(_focus_mode=False, cfg=Settings(), _settings_open=False, chat_busy=False,
        input=MagicMock(), pet=MagicMock(), interaction_card=MagicMock(), bubble=MagicMock(), update_prompt=MagicMock())
    buddy.pet.isVisible.return_value, buddy.pet.frozen, buddy.pet._dragging = True, False, False
    for widget in (buddy.input, buddy.interaction_card, buddy.bubble, buddy.update_prompt):
        widget.isVisible.return_value = False
    with patch('main.is_night', return_value=False), patch('main._is_fullscreen_foreground', return_value=False):
        assert Buddy._can_offer_interaction(buddy)
        buddy.bubble.isVisible.return_value = True
        assert not Buddy._can_offer_interaction(buddy)
        buddy.bubble.isVisible.return_value = False
    with patch('main.is_night', return_value=True), patch('main._is_fullscreen_foreground', return_value=False):
        assert not Buddy._can_offer_interaction(buddy)
    with patch('main.is_night', return_value=False), patch('main._is_fullscreen_foreground', return_value=True):
        assert not Buddy._can_offer_interaction(buddy)


def test_free_text_reaction_uses_gemini_only_with_budget_and_falls_back_locally():
    from main import Buddy
    from pet_interactions import interactions_for
    from tests.test_v307_fixes import Settings
    item = next(i for i in interactions_for('de') if not i.choices)
    buddy = SimpleNamespace(_active_interaction=item, pet=MagicMock(), _recent_fact_texts=lambda: ['a'],
        cfg=Settings({'privacy.remember': False, 'privacy.save_chats': False}),
        _dismiss_interaction=MagicMock(), _say=MagicMock(), _start_prompt_worker=MagicMock(),
        _award_friendship=MagicMock(return_value=(0, False, 1)),
        user_name=lambda: 'Boss', char_info=lambda: {'name': 'Kylie'})
    buddy.pet.character = 'cat_mochi'
    with patch('memory_store.get_memory_store'), patch('main._ai_ready', return_value=True):
        Buddy._complete_interaction(buddy, item.id, 'Pizza')
    buddy._start_prompt_worker.assert_called_once()
    buddy._say.assert_not_called()
    callback = buddy._start_prompt_worker.call_args.args[1]
    callback('', False)                                   # offline/Budget leer -> lokale Reaktion
    assert item.reply in buddy._say.call_args.args[0]
    callback('Mjam, Pizza!', True)
    assert 'Mjam, Pizza!' in buddy._say.call_args.args[0]
