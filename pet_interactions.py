"""Small, entirely local conversations and activities with the desktop pet."""
from __future__ import annotations

from dataclasses import dataclass
import hashlib
import json
import random


@dataclass(frozen=True)
class Choice:
    label: str
    reply: str
    action: str = 'happy'


@dataclass(frozen=True)
class Interaction:
    id: str
    question: str
    choices: tuple[Choice, ...] = ()
    reply: str = ''
    remember: bool = True
    kind: str = ''          # 'checkin' | 'recall' | '' (dann either/free nach choices)

    @property
    def type(self) -> str:
        return self.kind or ('either' if self.choices else 'free')


def interactions_for(language: str = 'de') -> tuple[Interaction, ...]:
    def t(de, en):
        return en if language == 'en' else de

    return (
        Interaction('drink', t('Was macht deinen Schreibtisch gemütlicher: Kaffee oder Tee?',
                               'What makes your desk cozier: coffee or tea?'), (
            Choice(t('Kaffee', 'Coffee'), t('Dann bewache ich die Kaffeepause. Du trinkst, ich kuschle!', 'I will guard the coffee break. You sip, I snuggle!')),
            Choice(t('Tee', 'Tea'), t('Ein warmer Tee und ein kleiner Begleiter. Das klingt nach uns!', 'Warm tea and a little companion. That sounds like us!')))),
        Interaction('weather', t('Ein freier Nachmittag: Regentag mit Decke oder Sonne im Grünen?',
                                 'A free afternoon: rainy blanket time or sunshine outdoors?'), (
            Choice(t('Decke & Regen', 'Blanket & rain'), t('Ich halte uns schon mal ein kuscheliges Plätzchen frei.', 'I will save us a cozy little spot.')),
            Choice(t('Ab ins Grüne', 'Go outdoors'), t('Dann sammeln wir schöne Gedanken für später!', 'Let us collect lovely thoughts for later!')))),
        Interaction('snack', t('Eine wichtige Flauschfrage: lieber süß oder herzhaft?', 'An important fluffy question: sweet or savory?'), (
            Choice(t('Süß', 'Sweet'), t('Dann bist du heute für die Kekse zuständig. Ich für die Gesellschaft!', 'You are in charge of cookies today. I will bring the company!')),
            Choice(t('Herzhaft', 'Savory'), t('Gute Wahl! Ich sitze ganz brav neben deinem Teller.', 'Good choice! I will sit very politely beside your plate.')))),
        Interaction('trip', t('Unser kleiner Traum-Ausflug: Meer oder Berge?', 'Our little dream trip: sea or mountains?'), (
            Choice(t('Meer', 'Sea'), t('Pfotenabdrücke im Sand! Ich passe auf deine Muscheln auf.', 'Pawprints in the sand! I will look after your shells.')),
            Choice(t('Berge', 'Mountains'), t('Ein Aussichtspunkt für dich und eine warme Tasche für mich!', 'A viewpoint for you and a warm pocket for me!')))),
        Interaction('evening', t('Heute Abend lieber ein gutes Buch oder ein gemütlicher Film?', 'A good book or a cozy movie tonight?'), (
            Choice(t('Ein Buch', 'A book'), t('Ich mache es mir neben dir bequem und höre beim Umblättern zu.', 'I will settle beside you and listen to the pages turning.')),
            Choice(t('Ein Film', 'A movie'), t('Abgemacht! Ich reserviere den kleinsten Platz auf dem Sofa.', 'Deal! I will reserve the smallest spot on the sofa.')))),
        Interaction('season', t('Was magst du lieber: bunte Herbstblätter oder Frühlingsblüten?', 'Which do you prefer: autumn leaves or spring blossoms?'), (
            Choice(t('Herbstblätter', 'Autumn leaves'), t('Rascheln, Kuschelsocken und warme Farben. Herrlich!', 'Rustling leaves, cozy socks and warm colors. Lovely!')),
            Choice(t('Frühlingsblüten', 'Spring blossoms'), t('Dann schicke ich dir einen winzigen Frühlingsgruß.', 'Then I am sending you a tiny spring greeting.')))),
        Interaction('music', t('Was begleitet dich lieber: leise Musik oder gemütliche Stille?', 'What keeps you company: soft music or cozy quiet?'), (
            Choice(t('Leise Musik', 'Soft music'), t('Ich wippe ganz leise mit. Nur ein kleines Pfötchen!', 'I will sway along very quietly. Just one little paw!')),
            Choice(t('Stille', 'Quiet'), t('Dann bin ich einfach still bei dir. Gesellschaft geht auch ohne Worte.', 'Then I will sit quietly with you. Company does not need words.')))),
        Interaction('adventure', t('Stell dir vor, wir gehen auf Entdeckungsreise: Zauberwald oder Sternenhimmel?', 'Imagine our next adventure: enchanted forest or starry sky?'), (
            Choice(t('Zauberwald', 'Magic forest'), t('Ich nehme einen Mini-Rucksack und ganz viel Mut mit!', 'I will bring a mini backpack and lots of courage!')),
            Choice(t('Sternenhimmel', 'Starry sky'), t('Unser Raumschiff bekommt natürlich eine Kuschelecke.', 'Our spaceship will have a snuggle corner, of course.')))),
        Interaction('pace', t('Was klingt heute besser: ein kleines Abenteuer oder ganz entspannt sein?', 'What sounds better today: a little adventure or taking it easy?'), (
            Choice(t('Abenteuer', 'Adventure'), t('Ich bin dabei! Auch kleine Schritte können aufregend sein.', 'Count me in! Even tiny steps can be exciting.')),
            Choice(t('Entspannen', 'Take it easy'), t('Heute darf es langsam gehen. Ich bleibe an deiner Seite.', 'It is okay to go slowly today. I will stay by your side.')))),
        Interaction('breakfast', t('Sonntagsfrühstück: Pfannkuchen oder frische Brötchen?', 'Sunday breakfast: pancakes or fresh rolls?'), (
            Choice(t('Pfannkuchen', 'Pancakes'), t('Ein gemütlicher Start! Ich bringe die gute Laune dazu.', 'A cozy start! I will bring the good mood.')),
            Choice(t('Brötchen', 'Fresh rolls'), t('Knusperfrühstück! Danach ruhen wir uns einen winzigen Moment aus.', 'A crunchy breakfast! Then we can rest for a tiny moment.')))),
        Interaction('home', t('Dein perfekter Wohlfühlort: Hütte im Wald oder kleines Haus am Wasser?', 'Your perfect cozy place: woodland cabin or little waterside home?'), (
            Choice(t('Waldhütte', 'Woodland cabin'), t('Draußen Blätter, drinnen Wärme. Ich wäre sofort eingezogen!', 'Leaves outside, warmth inside. I would move in right away!')),
            Choice(t('Am Wasser', 'By the water'), t('Wir schauen den Wellen zu. Ich passe auf, dass die Decke trocken bleibt.', 'We can watch the waves. I will keep the blanket dry.')))),
        Interaction('comfort', t('Was ist gemütlicher: dicke Socken oder ein großer Lieblingspulli?', 'What is cozier: thick socks or a favorite oversized sweater?'), (
            Choice(t('Kuschelsocken', 'Cozy socks'), t('Warme Füße, glückliche Pfoten. Das verstehe ich!', 'Warm feet, happy paws. I understand that!')),
            Choice(t('Lieblingspulli', 'Favorite sweater'), t('Da passt bestimmt noch ein kleines flauschiges Wesen dazu.', 'There must be room for one more little fluffy creature.')))),
        Interaction('bright_moment', t('Was war heute dein schönster kleiner Moment?', 'What was your loveliest little moment today?'),
                    reply=t('Danke fürs Erzählen. Ich freue mich, dass du diesen Moment mit mir teilst.', 'Thank you for telling me. I am glad you shared that moment with me.')),
        Interaction('looking_forward', t('Worauf freust du dich gerade? Etwas Kleines zählt auch!', 'What are you looking forward to? Tiny things count too!'),
                    reply=t('Das behalte ich für diesen Moment ganz warm bei uns. Schön, dass du mir davon erzählst.', 'I will keep that thought warm with us for a moment. Thank you for sharing.')),
        Interaction('tiny_win', t('Was hast du heute geschafft, auch wenn es nur eine Kleinigkeit war?', 'What did you manage today, even if it was something tiny?'),
                    reply=t('Das darf zählen. Ich schicke dir ein kleines anerkennendes Pfötchen!', 'That counts. I am sending you a little paw of appreciation!')),
        Interaction('cozy_idea', t('Wie würde dein perfekter gemütlicher Abend aussehen?', 'What would your perfect cozy evening look like?'),
                    reply=t('Danke, dass du mich ein bisschen in deine Welt mitnimmst. Ich leiste dir gern Gesellschaft.', 'Thank you for letting me into your world a little. I am happy to keep you company.')),
        Interaction('pet_treat', t('Ich habe extra meinen niedlichsten Blick geübt. Ein Mini-Leckerli?', 'I practiced my cutest look. A tiny treat?'), (
            Choice(t('Ein Leckerli', 'A little treat'), t('Mmmh, danke! Das war ein ganz besonderer kleiner Glücksmoment.', 'Mmm, thank you! That was a special little happy moment.'), 'treat'),
            Choice(t('Lieber kuscheln', 'Cuddles instead'), t('Eine Kuscheleinheit ist mindestens genauso schön!', 'A cuddle is just as lovely!'))), remember=False),
        Interaction('pet_dance', t('Ich hätte Lust auf einen winzigen Freudentanz. Machen wir mit?', 'I feel like doing a tiny happy dance. Shall we?'), (
            Choice(t('Tanz für mich!', 'Dance for me!'), t('Ein Pfötchen links, ein Pfötchen rechts… nur für dich!', 'One paw left, one paw right… just for you!'), 'dance'),
            Choice(t('Gemütlich bleiben', 'Stay cozy'), t('Abgemacht. Ich sitze einfach zufrieden bei dir.', 'Deal. I will just sit happily with you.'))), remember=False),
        Interaction('pet_stretch', t('Meine Pfötchen brauchen eine kleine Pause. Zusammen strecken?', 'My paws need a little break. Shall we stretch together?'), (
            Choice(t('Streeecken', 'Streeetch'), t('Ganz lang machen… und wieder locker lassen. Fein gemacht!', 'Stretch out… and relax again. Nicely done!'), 'stretch'),
            Choice(t('Nur ein Lächeln', 'Just a smile'), t('Das nehme ich auch. Hier kommt ein kleines Lächeln zurück!', 'I will take that too. Here is a little smile back!'))), remember=False),
        Interaction('pet_rest', t('Wollen wir eine Kuschelpause machen oder ein bisschen feiern?', 'Shall we have a cozy rest or a little celebration?'), (
            Choice(t('Kuschelpause', 'Cozy rest'), t('Dann rolle ich mich gemütlich ein. Du darfst auch kurz durchatmen.', 'Then I will curl up. You can take a little breather too.'), 'sleep'),
            Choice(t('Ein bisschen feiern', 'Celebrate a little'), t('Ein kleiner Konfettimoment für uns beide!', 'A tiny confetti moment for both of us!'), 'celebrate')), remember=False),

        # -- Weitere Entweder-oder-Fragen --
        Interaction('morning', t('Bist du eher Morgenmensch oder Nachteule?', 'Are you more of a morning person or a night owl?'), (
            Choice(t('Morgenmensch', 'Morning person'), t('Dann begrüße ich die Sonne mit dir. Gähn, aber glücklich!', 'Then I will greet the sun with you. Yawn, but happy!')),
            Choice(t('Nachteule', 'Night owl'), t('Ich halte die Pfoten warm, bis du fertig bist.', 'I will keep my paws warm until you are done.')))),
        Interaction('light', t('Was ist gemütlicher: Kerzenschein oder eine kleine Lichterkette?', 'What is cozier: candlelight or tiny fairy lights?'), (
            Choice(t('Kerzenschein', 'Candlelight'), t('Flackerndes Licht und ein Schnurr-Geräusch. Perfekt!', 'Flickering light and a purr. Perfect!')),
            Choice(t('Lichterkette', 'Fairy lights'), t('Glitzerpünktchen im Fell, so mag ich das!', 'Sparkles on my fur, just how I like it!')))),
        Interaction('winter', t('Winterfrage: Schneespaziergang oder Platz an der Heizung?', 'Winter question: snowy walk or a spot by the heater?'), (
            Choice(t('Schneespaziergang', 'Snowy walk'), t('Knirsch, knirsch! Ich hüpfe in deine Fußstapfen.', 'Crunch, crunch! I will hop in your footprints.')),
            Choice(t('An der Heizung', 'By the heater'), t('Der beste Platz der Welt. Rutsch mal, ich komme!', 'The best spot in the world. Scoot over, I am coming!')))),
        Interaction('sweets', t('Kleine Naschfrage: Schokolade oder Gummibärchen?', 'Tiny snack question: chocolate or gummy bears?'), (
            Choice(t('Schokolade', 'Chocolate'), t('Ich schnuppere nur und schwärme leise mit.', 'I will only sniff it and swoon quietly.')),
            Choice(t('Gummibärchen', 'Gummy bears'), t('Bunt und quietschig! Das passt zu meiner Laune.', 'Colorful and squishy! That matches my mood.')))),
        Interaction('colors', t('Welche Farben magst du lieber: sanfte Pastelltöne oder kräftige Farben?', 'Which colors do you like better: soft pastels or bold colors?'), (
            Choice(t('Pastell', 'Pastel'), t('Zuckerwatte-Farben, wie in meinen Träumen.', 'Cotton-candy colors, like in my dreams.')),
            Choice(t('Kräftig', 'Bold'), t('Mutig und bunt! Ich glänze mit.', 'Brave and bright! I will shine along.')))),
        Interaction('hobby_pick', t('Was tust du lieber: etwas basteln oder draußen spazieren?', 'What do you prefer: crafting something or a walk outside?'), (
            Choice(t('Basteln', 'Crafting'), t('Ich passe auf, dass kein Garn davonrollt. Pfote drauf!', 'I will make sure no yarn rolls away. Paw on it!')),
            Choice(t('Spazieren', 'A walk'), t('Frische Luft und neue Gerüche. Ich schnuppere in Gedanken mit!', 'Fresh air and new smells. I will sniff along in spirit!')))),
        Interaction('sounds', t('Welcher Klang beruhigt dich mehr: Regen oder knisterndes Kaminfeuer?', 'Which sound calms you more: rain or a crackling fireplace?'), (
            Choice(t('Regen', 'Rain'), t('Pitsch, patsch… dazu ein Schläfchen. Wunderbar.', 'Pitter-patter… plus a nap. Wonderful.')),
            Choice(t('Kaminfeuer', 'Fireplace'), t('Knister, knister. Ich liege schon auf dem Teppich!', 'Crackle, crackle. I am already on the rug!')))),
        Interaction('planner', t('Bist du eher Listen-Fan oder spontan?', 'Are you more of a list lover or spontaneous?'), (
            Choice(t('Listen-Fan', 'List lover'), t('Abhaken macht glücklich! Ich zähle die Pfötchen mit.', 'Checking things off is happy-making! I will count paws along.')),
            Choice(t('Spontan', 'Spontaneous'), t('Dann ist jeder Tag eine kleine Überraschung!', 'Then every day is a little surprise!')))),

        # -- Kennenlernen / Freitext --
        Interaction('fav_food', t('Was isst du richtig gern? Verrate mir dein Lieblingsessen!', 'What do you really love to eat? Tell me your favorite food!'),
                    reply=t('Mmh, das klingt lecker! Ich merke mir das mit der Nase.', 'Mmm, that sounds tasty! I will remember it with my nose.')),
        Interaction('free_time', t('Was machst du in deiner Freizeit am liebsten?', 'What do you like to do in your free time most?'),
                    reply=t('Spannend! So lerne ich dich Stück für Stück kennen.', 'How exciting! That is how I get to know you bit by bit.')),
        Interaction('smile', t('Was bringt dich zuverlässig zum Lächeln?', 'What reliably makes you smile?'),
                    reply=t('Das ist schön! Ich hoffe, ich zähle auch ein bisschen dazu.', 'That is lovely! I hope I count a little bit, too.')),
        Interaction('wish', t('Hast du einen kleinen Wunsch für diese Woche?', 'Do you have a tiny wish for this week?'),
                    reply=t('Ich drücke dir ganz fest die Pfoten dafür!', 'I am crossing my paws for you!')),
        Interaction('fav_place', t('Wo bist du am allerliebsten, wenn du dich ausruhst?', 'Where do you like to be most when you rest?'),
                    reply=t('Klingt nach einem Wohlfühlort. Danke fürs Teilen!', 'Sounds like a comfort spot. Thanks for sharing!')),

        # -- Tages-Check-in (3 Emojis) --
        Interaction('checkin_mood', t('Wie fühlst du dich gerade?', 'How are you feeling right now?'), (
            Choice(t('😊 Gut', '😊 Good'), t('Das freut mich! Dann strahlen wir zusammen.', 'I am glad! Then we can glow together.')),
            Choice(t('😐 Geht so', '😐 So-so'), t('Das ist okay. Ich bleibe einfach bei dir.', 'That is okay. I will just stay with you.')),
            Choice(t('😴 Müde', '😴 Tired'), t('Dann gönn dir gleich eine kleine Pause, ja?', 'Then treat yourself to a little break soon, okay?'), 'sleep')),
                    remember=False, kind='checkin'),
        Interaction('checkin_day', t('Wie läuft dein Tag bisher?', 'How is your day going so far?'), (
            Choice(t('🌞 Sonnig', '🌞 Sunny'), t('Wunderbar! Ich genieße deine gute Laune mit.', 'Wonderful! I am enjoying your good mood.')),
            Choice(t('⛅ Wechselhaft', '⛅ Mixed'), t('Mal so, mal so. Ich halte dir die Pfoten.', 'Some of this, some of that. Paws crossed for you.')),
            Choice(t('🌧️ Regnerisch', '🌧️ Rainy'), t('Komm, wir kuscheln den Regen weg.', 'Come on, let us cuddle the rain away.'))),
                    remember=False, kind='checkin'),
        Interaction('checkin_energy', t('Wie voll ist dein Energie-Akku?', 'How full is your energy battery?'), (
            Choice(t('🔋 Voll', '🔋 Full'), t('Super! Dann los, ich feuere dich an.', 'Great! Go for it, I am cheering you on.'), 'dance'),
            Choice(t('🪫 Halb', '🪫 Half'), t('Halb voll ist auch voll. Kleine Schritte!', 'Half full counts, too. Tiny steps!')),
            Choice(t('😮‍💨 Fast leer', '😮‍💨 Almost empty'), t('Kurz durchatmen. Ich passe auf dich auf.', 'Breathe for a moment. I will watch over you.'), 'sleep')),
                    remember=False, kind='checkin'),
        Interaction('checkin_water', t('Hast du heute schon genug getrunken?', 'Have you had enough to drink today?'), (
            Choice(t('💧 Ja!', '💧 Yes!'), t('Prima, brav gemacht!', 'Great, well done!')),
            Choice(t('☕ Nur Kaffee', '☕ Only coffee'), t('Ein Schlückchen Wasser dazu wäre fein.', 'A sip of water on the side would be nice.')),
            Choice(t('🙈 Oje, nein', '🙈 Oops, no'), t('Dann hol dir gleich ein Glas. Ich warte hier.', 'Then grab a glass now. I will wait here.'))),
                    remember=False, kind='checkin'),
    )


def recall_for(facts, language: str = 'de') -> Interaction | None:
    """„Erinnerst du dich?“ aus einem gespeicherten Kennenlern-Fakt; None ohne passenden Fakt."""
    def t(de, en):
        return en if language == 'en' else de

    usable = [f for f in facts or () if f.get('kind', 'fact') == 'fact' and not f.get('due_date')
              and ' → ' in str(f.get('text', ''))]
    if not usable:
        return None
    fact = random.choice(usable)
    q, a = (part.strip()[:100] for part in str(fact['text']).split(' → ', 1))
    question = (t('Ich erinnere mich: „{q}“ – du sagtest „{a}“. Stimmt das noch?',
                  'I remember: “{q}” – you said “{a}”. Is that still true?'),
                t('Ich habe mir gemerkt: {a}. (Auf „{q}“.) Ist das noch so?',
                  'I made a note: {a}. (For “{q}”.) Is that still so?'))[int(fact.get('id', 0)) % 2]
    return Interaction(f"recall{fact.get('id', 0)}", question.format(q=q, a=a), (
        Choice(t('Ja, genau!', 'Yes, exactly!'), t('Yay, ich habe gut aufgepasst!', 'Yay, I paid good attention!')),
        Choice(t('Hat sich geändert', 'It changed'), t('Danke, dass du mich auf dem Laufenden hältst!', 'Thanks for keeping me up to date!'))),
        remember=False, kind='recall')


def gem_id(text: str) -> str:
    return 'gem' + hashlib.sha1(text.encode('utf-8')).hexdigest()[:8]


def cached_interaction(entry: dict, language: str = 'de') -> Interaction:
    """Gecachte (bereits validierte) Gemini-Frage als Interaction."""
    def t(de, en):
        return en if language == 'en' else de

    reply = t('Schön, das merke ich mir! Danke fürs Verraten.', 'Lovely, I will remember that! Thanks for telling me.')
    return Interaction(gem_id(entry['text']), entry['text'],
                       tuple(Choice(o, reply) for o in entry.get('options') or ()), reply)


def choose_interaction(recent: list[str], language: str = 'de', facts=(), cached=()) -> Interaction:
    """Lokaler Pool als Basis; gecachte Gemini-Fragen und „Erinnerst du dich?“ werden untergemischt."""
    skip = recent[-6:]
    fresh = [c for c in (cached_interaction(e, language) for e in parse_batch(json.dumps(list(cached or ())))) if c.id not in skip]
    if fresh and random.random() < 0.5:
        return random.choice(fresh)
    recall = recall_for(facts, language)
    if recall and recall.id not in skip and random.random() < 0.15:
        return recall
    items = interactions_for(language)
    return random.choice([item for item in items if item.id not in skip] or items)


def build_batch_prompt(info: dict, user: str, facts: list[str], language: str = 'de') -> str:
    lang = 'English' if language == 'en' else 'Deutsch'
    known = ' | '.join(facts[:5]) or '-'
    return (f"Du bist {info.get('name', 'Kylie')}, ein suesser Desktop-Begleiter von {user}. "
            f"Bekannt ueber {user}: {known}\n"
            f"Erfinde 5 neue, kurze, liebevolle Fragen ({lang}) an {user}. "
            'Antworte NUR mit JSON: [{"type":"either","text":"...","options":["A","B"]},{"type":"free","text":"..."}]. '
            '"either" hat genau 2 kurze Optionen, "free" keine. Text hoechstens 120 Zeichen, keine Links, nichts zum PC-Steuern.')


def build_reaction_prompt(item: Interaction, answer: str, info: dict, user: str, facts: list[str]) -> str:
    known = ' | '.join(facts[:5]) or '-'
    return (f"Du bist {info.get('name', 'Kylie')} ({info.get('species', 'Katze')} {info.get('emoji', '')}). "
            f"{info.get('ai_persona', '')} Typischer Laut: {info.get('sound', '')}. Bekannt ueber {user}: {known}\n"
            f'Du hast gefragt: "{item.question}"\n{user} antwortet: "{answer}"\n'
            'Reagiere in der Stimme deiner Figur in 1-2 kurzen Saetzen, hoechstens 1 Emoji, stelle keine neue Frage.')


def parse_batch(text: str) -> list[dict]:
    """Strikte Validierung der Gemini-Antwort; kaputtes JSON oder Unfug -> []."""
    try:
        raw = (text or '').strip()
        if raw.startswith('```'):
            raw = raw.strip('`').removeprefix('json').strip()
        data = json.loads(raw)
        if isinstance(data, dict):
            data = data.get('questions')
        if not isinstance(data, list):
            return []
    except (ValueError, TypeError):
        return []
    out, seen = [], set()
    for entry in data:
        if not isinstance(entry, dict):
            continue
        kind, q, opts = entry.get('type'), entry.get('text'), entry.get('options') or []
        if kind not in ('either', 'free') or not isinstance(q, str) or not 8 <= len(q.strip()) <= 140:
            continue
        q = ' '.join(q.split())
        if kind == 'either':
            if (not isinstance(opts, list) or len(opts) != 2
                    or not all(isinstance(o, str) and 1 <= len(o.strip()) <= 30 for o in opts)
                    or opts[0].strip() == opts[1].strip()):
                continue
            opts = [o.strip() for o in opts]
        elif opts:
            continue
        if q in seen:
            continue
        seen.add(q)
        out.append({'type': kind, 'text': q, 'options': opts if kind == 'either' else []})
    return out[:5]


def reaction_for(item: Interaction, answer, character: str, name: str, language: str = 'de'):
    if item.choices:
        if type(answer) is not int or not 0 <= answer < len(item.choices):
            return None
        choice = item.choices[answer]
        reply, action = choice.reply, choice.action
    else:
        if not isinstance(answer, str) or not answer.strip() or len(answer) > 280:
            return None
        reply, action = item.reply, 'happy'
    if 'fox' in character:
        sound = 'Yip~' if language == 'en' else 'Fiep~'
    elif 'bunny' in character:
        sound = 'Snuggle~' if language == 'en' else 'Mümmel~'
    elif character.startswith('dog_'):
        sound = 'Woof~' if language == 'en' else 'Wuff~'
    elif character.startswith('cat_'):
        sound = 'Purr~' if language == 'en' else 'Schnurr~'
    else:
        sound = '✨'
    return f'{name}: {sound} {reply}', action


def save_answer(store, cfg, item: Interaction, answer, reply: str, character: str) -> None:
    if reaction_for(item, answer, character, '', 'de') is None:
        return
    text = item.choices[answer].label if item.choices else answer.strip()
    if cfg.get('privacy.remember', True) and item.remember:
        store.add_fact(f'{item.question} → {text}')
    if cfg.get('privacy.save_chats', True):
        store.add_message('assistant', item.question, character)
        store.add_message('user', text, character)
        store.add_message('assistant', reply, character)
