//! Short scenes for the station. No timers to beat, extra rewards or writes to the save.
use super::*;

pub(super) struct Moment {
    pub(super) opening: &'static str,
    pub(super) gesture: &'static str,
    pub(super) reply: &'static str,
}

impl Moment {
    pub(super) fn show(&self, ui: &mut egui::Ui, since: &mut Option<f64>) {
        ui.label(RichText::new(self.opening).italics());
        if since.is_none() && ui.button(self.gesture).clicked() {
            *since = Some(ui.input(|i| i.time));
            ui.ctx().request_repaint();
        }
        if since.is_some() {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(12, 8))
                .corner_radius(CornerRadius::same(12))
                .fill(COL_ACCENT().gamma_multiply(0.13))
                .show(ui, |ui| {
                    ui.label(RichText::new(self.reply).size(15.5).color(COL_TEXT()));
                });
        }
    }
}

pub(super) fn warmth(ui: &egui::Ui, rect: egui::Rect, since: f64) {
    let t = if crate::theme::reduced_motion() { 1.0 } else { ((ui.input(|i| i.time) - since) as f32 / 0.8).clamp(0.0, 1.0) };
    if t < 1.0 {
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
    let center = rect.right_top() + egui::vec2(-7.0, 15.0 - 9.0 * t);
    let radius = 8.5 + 2.0 * (t * std::f32::consts::PI).sin();
    ui.painter().circle_filled(center, radius, Color32::from_rgb(157, 57, 82));
    ui.painter().text(center, egui::Align2::CENTER_CENTER, "♥", egui::FontId::proportional(radius * 1.5), Color32::WHITE);
}

/// Both sides are tied to the exact saved value. A missing or future option must never
/// invent a memory. Byte and Pip have their own interactive scenes in StoryUi::revisit.
pub(super) fn moment(thread: &str, choice: &str, en: bool) -> Option<Moment> {
    let (a, b, action, act, c, d) = match (thread, choice) {
        ("T01", "decke") => ("Vier Pfoten halten die Decke fest. Eine Ecke zittert.", "Four paws pin the blanket down. One corner is trembling.",
            "An der Ecke zupfen", "Tug the corner", "Kylie hebt eine Pfote. „Na gut. Aber die kalten Füße kommen in die Mitte.“", "Kylie lifts a paw. “All right. Cold feet go in the middle, though.”"),
        ("T01", "burg") => ("Ein Schwanz bewacht den Eingang zur Deckenburg.", "A tail guards the blanket fort.",
            "Ganz leise anklopfen", "Knock very softly", "„Kennwort?“ Noch bevor du antwortest, zieht Kylie dich unter die Decke. „War richtig.“", "“Password?” Before you can answer, Kylie pulls you under the blanket. “Correct.”"),
        ("T02", "taktgeber") => ("Luna zählt bis drei. Dann hält sie die Pfote in der Luft.", "Luna counts to three. Her paw hangs in the air.",
            "Den vierten Schlag tippen", "Tap the fourth beat", "„Da bist du ja.“ Sie spielt die Stelle noch einmal. Und lässt dir wieder die Vier.", "“There you are.” She plays the passage again, leaving the four for you."),
        ("T02", "blumentopf") => ("Ein weißes Blütenblatt steckt in Lunas Notenheft.", "A white petal peeks out of Luna’s sheet music.",
            "Das Heft aufschlagen", "Open the music book", "Über der Pause klebt eine zweite Blüte. „Hier sitzen wir immer, wenn das Stück zu Ende ist.“", "A second flower rests above the pause. “This is where we always sit when the piece ends.”"),
        ("T03", "adresse") => ("Hachi hat die neue Adresse gemalt. Der letzte Strich ist ziemlich krumm.", "Hachi has painted the new address. The last line is very crooked.",
            "Den Strich nachfahren", "Trace the line", "„Das ist der Weg zu dir! Also … der Weg, wenn man unterwegs alle Enten begrüßt.“", "“That’s the way to you! Well … if you say hello to every duck.”"),
        ("T03", "treffpunkt") => ("Am Treffpunkt sitzt Hachi. Sein Schwanz fegt die Bank sauber.", "Hachi’s tail is sweeping the bench at your meeting spot.",
            "Neben ihn rutschen", "Scoot up beside him", "„Wuff! Ich war gar nicht zu früh. Nur … zweimal hier.“ Jetzt lehnt er sein ganzes Gewicht an dich.", "“Woof! I wasn’t early. I just … came twice.” He leans his whole weight against you."),
        ("T04", "parcours") => ("Balu steht einen Schritt vor dem Ziel und blickt zurück.", "Balu stops one step short of the finish and looks back.",
            "Eine Pfote nehmen", "Take a paw", "Ihr geht gleichzeitig über die Linie. Balus Schwanz kommt als Dritter an.", "You cross the line together. Balu’s tail comes in third."),
        ("T04", "picknick") => ("Unter der Zielflagge liegen zwei Brote. Eines hat ein Loch.", "Two slices of bread lie under the finish flag. One has a hole in it.",
            "Durch das Loch schauen", "Look through the hole", "Auf der anderen Seite wartet eine feuchte Nase. „Ich hab dir das Herz ausgestochen. Das Herz ist noch da!“", "A wet nose waits on the other side. “I cut you a heart. I still have the heart!”"),
        ("T05", "knopf") => ("Drago hält die beiden Glasknöpfe so still, dass seine Flügel zittern.", "Drago holds the two glass buttons so still his wings tremble.",
            "Einen davon nehmen", "Take one", "Seine Flügel sinken. „Jetzt können wir beide einen verlieren.“ Ein winziger Rauchring steigt auf. „Lieber nicht.“", "His wings relax. “Now we can both lose one.” A tiny smoke ring rises. “Let’s not.”"),
        ("T05", "fassung") => ("Der Knopf sitzt in seiner Fassung. Drago dreht ihn vom Licht weg.", "The button is snug in its setting. Drago turns it away from the light.",
            "Die Hand dahinterhalten", "Hold a hand behind it", "Ein grüner Punkt wandert über deine Hand. „Guck. Licht machen kann ich schon.“", "A green dot travels across your hand. “Look. I can make light already.”"),
        ("T07", "gruseloper") => ("Hinter dem Vorhang übt Spooky einen entsetzlichen Schrei. Sehr leise.", "Behind the curtain, Spooky practises a terrible scream. Very quietly.",
            "Leise zurückspuken", "Haunt back softly", "Zwei Hüte zittern. „Ein Duett! Jetzt traue ich mich auch an die hohe Stelle.“", "Two hats tremble. “A duet! Now I dare to sing the high part.”"),
        ("T07", "komoedie") => ("Spooky verbeugt sich. Der Hut bleibt oben.", "Spooky bows. The hat stays up.",
            "Auch dem Hut applaudieren", "Clap for the hat too", "Der Hut verbeugt sich extra. Spooky flüstert gerührt: „Sein erster eigener Applaus.“", "The hat takes a bow of its own. Spooky whispers, quite moved, “His first solo applause.”"),
        ("T08", "muschel") => ("In Lottis Antwortmuschel klopft es zweimal.", "There are two taps inside Lotti’s answering shell.",
            "Zweimal zurückklopfen", "Tap twice in reply", "Vom Steg bis zu dir steigt eine Reihe Bläschen auf. Das letzte bleibt an deiner Nasenspitze hängen.", "A trail of bubbles leads from the jetty to you. The last one clings to the tip of your nose."),
        ("T08", "brief") => ("Der schwimmende Brief ist wieder da. Eine Ecke ist trocken geblieben.", "The floating letter is back. One corner stayed dry.",
            "Die Ecke anheben", "Lift the corner", "Lotti hat eine winzige Sonne daruntergemalt. „Damit du weißt, wo oben ist, wenn du mal zu Besuch kommst.“", "Lotti painted a tiny sun underneath. “So you’ll know which way is up when you come to visit.”"),
        ("T10", "spiegel") => ("Im Spiegel unter dem Tisch fehlt ein Stück der blauen Wiese.", "Part of the blue meadow is missing from the mirror under the table.",
            "Dich zu Mimi beugen", "Bend down beside Mimi", "Jetzt passt ihr beide ins Bild. Mimi malt eine winzige blaue Blume genau zwischen eure Spiegelbilder.", "Now you both fit. Mimi paints a tiny blue flower right between your reflections."),
        ("T10", "fuehrung") => ("Mimi hält am letzten Bild der Führung zwei kleine Plätze frei.", "Mimi has saved two little spots at the last picture on the tour.",
            "Auf Kniehöhe warten", "Wait at knee height", "„Hier endet die Führung.“ Mimi setzt sich zu dir. „Hier fängt mein Lieblingsteil an.“", "“This is the end of the tour.” Mimi sits beside you. “This is where my favourite part starts.”"),
        ("T11", "mondfuehrung") => ("Am Brunnen schaukelt der Mond in zwei kleinen Kreisen.", "The moon rocks in two small circles in the fountain.",
            "Eine dritte Welle machen", "Make a third ripple", "Kitsune lächelt. „Drei Monde zum Preis von einem. Der kleinste ist für den Enkel.“", "Kitsune smiles. “Three moons for the price of one. The smallest is for the grandson.”"),
        ("T11", "flaeschchen") => ("Kitsune hält ein leeres Fläschchen gegen den Himmel.", "Kitsune holds an empty bottle up to the sky.",
            "Den Korken bereithalten", "Hold the cork ready", "Eine Wolke schiebt sich vor den Mond. Kitsune wartet. „Wir können uns Zeit lassen. Das steht jetzt auch auf dem Etikett.“", "A cloud covers the moon. Kitsune waits. “We can take our time. It says so on the label now.”"),
        ("T12", "anruf") => ("Aus dem Hörer zischt es. Aus Paos Topf auch.", "A hiss comes down the phone. Pao’s pot hisses back.",
            "Die beiden Deckel zählen", "Count the two lids", "Klick. Klick. Dann lachen die Brüder gleichzeitig. Pao hält dir den Hörer ans Ohr, damit du mittendrin bist.", "Click. Click. The brothers laugh at the same time. Pao holds the phone to your ear so you’re right there with them."),
        ("T12", "briefe") => ("Paos Rezept hat am Rand kaum noch Platz.", "There’s almost no room left in the margin of Pao’s recipe.",
            "Das Blatt umdrehen", "Turn the page", "Hinten stehen drei kleine Worte in der Schrift seines Bruders. „Für drei kochen.“ Pao zählt euch noch einmal nach.", "Three little words on the back, in his brother’s writing. “Cook for three.” Pao counts you all again."),
        ("T13", "haltestelle") => ("An der Sonnenhaltestelle wartet Hamsti mit einem winzigen Koffer.", "Hamsti waits at the sunny stop with a tiny suitcase.",
            "Den Koffer öffnen", "Open the suitcase", "Zwei Kissen, beide etwas zerdrückt. „Eine lange Reise.“ Ihr fahrt bis zur anderen Fensterseite.", "Two cushions, both a bit squashed. “A long journey.” You travel to the other side of the window."),
        ("T13", "reisestand") => ("Hamsti locht eine Fahrkarte nach Hause. Dann noch eine.", "Hamsti punches a ticket home. Then another.",
            "Die zweite Karte nehmen", "Take the second ticket", "„Fensterplatz oder Fensterplatz?“ Hamsti hält dir beide Backen hin. In jeder steckt ein Sonnenblumenkern.", "“Window seat or window seat?” Hamsti offers both cheeks. Each holds a sunflower seed."),
        ("T14", "zeichnung") => ("Roki wischt einen Fettfleck von der Werkstattzeichnung.", "Roki rubs a grease mark off the workshop drawing.",
            "Auf die Unterschrift zeigen", "Point to the signature", "„Ja. Mein Name.“ Er poliert die Scheibe noch einmal, genau dort, wo die Buchstaben stehen.", "“Yes. My name.” He polishes the glass again, right over the letters."),
        ("T14", "hoerstation") => ("An der Hörstation hält Roki den Finger über der Starttaste.", "At the listening post Roki holds a finger over the play button.",
            "Gemeinsam zuhören", "Listen together", "„Das bin ich.“ Beim zweiten Mal spricht er die Erklärung mit. Beim dritten Mal singt er sie.", "“That’s me.” The second time he recites the explanation along with it. The third time he sings it."),
        ("T15", "lichtpunkte") => ("Am Teich leuchten alle Punkte bis auf einen.", "Every light at the pond is on except one.",
            "Den letzten Punkt berühren", "Touch the last light", "Dein Licht geht an. Kero rückt so nah heran, dass eure Spiegelbilder einen einzigen Kreis bilden.", "Your light comes on. Kero moves so close that your reflections make a single circle."),
        ("T15", "wortwechsel") => ("„Quak.“ Kero wartet. Ein Blatt treibt zwischen euch hindurch.", "“Ribbit.” Kero waits. A leaf floats between you.",
            "Nach der Pause antworten", "Reply after the pause", "„Quak, quak.“ Kero blinzelt zufrieden. Jetzt darf die Pause so lang sein, wie ihr beide wollt.", "“Ribbit, ribbit.” Kero blinks happily. Now the pause can last as long as you both like."),
        ("T16", "papier") => ("Eine Papierflocke liegt in Flockes Fell.", "A paper snowflake rests in Flocke’s fur.",
            "Die Flocke auffangen", "Catch the snowflake", "„Die schmilzt nicht.“ Flocke legt die Nase daran. „Auch wenn ich ganz lange so bleibe.“", "“This one won’t melt.” Flocke rests a nose against it. “Even if I stay like this for ages.”"),
        ("T16", "daumenkino") => ("Im Daumenkino kleben zwei Seiten zusammen.", "Two pages of the flipbook are stuck together.",
            "Vorsichtig weiterblättern", "Gently turn the page", "Neben der kleinen Spur im Schnee ist eine zweite aufgetaucht. Flocke hat deine Schritte dazugezeichnet.", "A second trail has appeared beside the little tracks in the snow. Flocke drew your footsteps in."),
        ("T17", "gast") => ("Der Henkel der zweiten Tasse zeigt zur Tür.", "The handle of the second cup points towards the door.",
            "Den Henkel zu dir drehen", "Turn the handle towards you", "Kakaos Ohren sinken entspannt auf den Tisch. „Ach, du bist es.“ Zum ersten Mal trinkt er den ersten Schluck vor dir.", "Kakao’s ears settle softly on the table. “Oh, it’s you.” For the first time, he takes the first sip before you do."),
        ("T17", "sitzen") => ("Kakao schiebt den Stuhl neben sich ein Stück zurück.", "Kakao eases the chair beside him back a little.",
            "Dich wieder dazusetzen", "Sit beside him again", "Ihr trinkt schweigend. Als ihr die Tassen absetzt, bleiben zwei braune Kreise auf dem Tisch. Sie berühren sich.", "You drink in silence. When you put down your cups, two brown rings remain on the table. They touch."),
        _ => return None,
    };
    let (opening, gesture, reply) = if en { (b, act, d) } else { (a, action, c) };
    Some(Moment { opening, gesture, reply })
}
