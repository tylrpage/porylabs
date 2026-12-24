# Card gaps

Cards the card-writer skipped, grouped by what's missing. One entry per gap; each lists the
cards it blocks (more cards on a line = a more valuable gap to close). Remove a card when its
file lands.

## DSL word / Effect

- **Ability condition ("has the Festival Lead Ability")** (1): Thwackey TWM-15.

- **An attack's damage to Pokémon other than the Active** (`damage_to`, built, #276). Written with
  it: Fezandipiti ex ASC-142, Steven's Skarmory DRI-142, Emolga TWM-69, Mewtwo ex 30C-64, Hippowdon
  DRI-106, Kyurem ex BLK-28, Sigilyph WHT-38, Shaymin DRI-10. It completes these with no other word
  (the most played, Fezandipiti ex, is written; none of these is in the test decklists, so they are
  in set order): Cinderace ex ASC-38, Shaymin TEF-13 ("ex or V": no Pokémon V is
  Standard), Turtonator TEF-35, Pikachu TEF-51, Iron
  Valiant TEF-79, Girafarig TWM-83, Sandslash TWM-98, Pawmi SCR-56, Ninetales SSP-17, Centiskorch
  SSP-28, Mantine SSP-40, Latios SSP-77, Vaporeon ex PRE-23, Suicune PRE-24, Regice JTG-42, Hop's
  Sandaconda JTG-87, Hop's Corviknight JTG-108, Hop's Zacian ex JTG-111, Cynthia's Milotic DRI-53,
  Manectric DRI-76, Zebstrika WHT-32, Raboot MEG-27, Frosmoth MEG-43, Stonjourner MEG-81, Lopunny
  MEG-108, Gloom PFL-2, Prinplup PFL-28, Glastrier ASC-54, Mega Starmie ex POR-21, Diggersby POR-65,
  Pikachu 30C-25, Pikachu 30C-38, Zeraora 30C-57, Groudon 30C-82, Lucario 30C-83, Ferrothorn
  30C-104, Shaymin DLR-8, Meowscarada ex DLR-14, Cyclizar DLR-76.
- **Look at the top cards of the deck, take some into the hand** (`look_at_top`, built, #278). Written
  with it: Drakloak ASC-159, Bug Catching Set PRE-102, Pokégear 3.0 BLK-84, Tatsugiri TWM-131, Roto-Stick
  PRE-127, Delibird DLR-79, Hassel TWM-151, Explorer's Guidance PRE-107. It completes Tropius PBL-1
  with no other word. Each of these needs one more thing:
  - **One of each of two kinds** ("a Pokémon and a Trainer card"): Drayton SSP-174.
  - **A look whose cards go onto the Bench**: Reuniclus TEF-72, Tatsugiri ex SSP-142, Mega Delphox ex
    PBL-8; Grimsley's Move PFL-90 also "You can't use this card during your first turn".
  - **The bottom of the deck**: Dusk Ball SSP-175.
  - **Cards put back in any order** (the order step is built, `effect/shared/on_top.rs`; the look has no such
    `rest` yet): Deduction Kit SSP-171 (or shuffled onto the bottom), Raifort TWM-161
    (discard any number first), Iron Valiant TEF-80.
  - **A look at the top card, which may be discarded**: Morpeko TWM-72, Rockruff JTG-84, Litwick WHT-16.
  - **The opponent's deck**: Inkay SFA-33, Team Rocket's Dottler DRI-88, Gothorita WHT-42.
- **Cards put on top of the deck, in an order the player picks** (`search` to `DeckTop`, from the deck or the
  hand, built, #303; the solver reads it, #319). Written with it: Ciphermaniac's Codebreaking PRE-104, Academy at Night SFA-54. It completes
  Dialga SSP-135 and Crobat CRI-51 with no other word. Misty's Psyduck DRI-45 also discards the bottom card
  of the deck and goes on top of it from play.
- **Look at the top cards of the deck, attach some** (`look_at_top` onto Pokémon, built, #284). Written with
  it: Waitress ASC-215, Mega Rayquaza ex DLR-84, Metang TEF-114, Grumpig MEG-63, Kommo-o DLR-75. Lapras ex
  SCR-32 needs one more thing: damage "for each Energy attached to this Pokémon" (below).
- **Damage for each Energy attached to all of your Pokémon** (`energy_attached`, built, #284; written with
  it: Mega Rayquaza ex DLR-84). It gives these their attack's damage: Hydrapple ex PRE-11, Mega Gardevoir ex
  ASC-89, Xerneas CRI-42. For each **type** of Basic Energy (Sylveon ex 30C-71) and for each Pokémon Tool
  (the Rotoms' Gadget Show) are other counts. **Of any type** ("for each Energy attached", as on Lapras ex)
  isn't a value yet: the goal counts Energy of any type by the card, and such damage counts what the cards
  provide, so an Energy card that provides 2 would count 1.
- **Attaching Energy from the discard pile** (`attach`, built, #279: which cards, how many, which of your
  Pokémon may get them, and all on one, one each or in any way). Written with it: Rosa's Encouragement
  POR-84, Glass Trumpet ASC-189, Mega Lucario ex ASC-113 (Aura Jab), Philippe CRI-79, Reboot Pod TEF-158,
  Eelektrik ASC-60, Pawmot DLR-39, Blaziken ex JTG-24, Archaludon ex SSP-130, and before them Wondrous Patch
  and N's PP Up. It completes these with no other word (set order): Lycanroc TEF-90, Mudsdale TEF-92,
  Furfrou SFA-51, Jirachi SCR-98, Oricorio SSP-26, Oricorio SSP-89, Druddigon JTG-115, Mewtwo 30C-63. Each of
  these needs one more thing:
  - **"to this Pokémon"** (the engine and the description have it since #284, for a look; `attach` has yet to
    take `this_pokemon()`, with its tests): Team Rocket's Spidops ASC-19 (Rocket Rush also damage for each of your Team
    Rocket's Pokémon), Regice ex ASC-48, Regirock ex ASC-107, Registeel ex ASC-145, Varoom TWM-124, Landorus
    SSP-110 (any Energy card), Landorus BLK-53.
  - **A named Special Energy, to this Pokémon**: Lycanroc JTG-85 (Spiky Energy; Clamping Fangs also damage for
    each damage counter on the opponent's Active).
  - **"this Pokémon is Knocked Out"**, a Knock Out by its own Ability: Magneton SSP-59.
  - **How many from coin flips** ("up to the number of heads"): Pachirisu PR-SV-158, Smeargle PFL-80.
- **Attaching Energy from the deck** (`attach(Deck, …)`, built, #280: a search, so it may find fewer or none;
  `.of_different_types()`, `.first_into_your_hand(n)`, and the condition `attached_to_your_active()`). Written
  with it: Crispin PRE-105, Janine's Secret Art PRE-112, Steven's Metagross ex DRI-145, Marnie's Grimmsnarl ex
  DRI-136. It completes these texts with no other word (set order): Boltund TEF-59, Miraidon TEF-121, Joltik
  SCR-50 (two searches, one shuffle), Smoochum SSP-75, Altaria SSP-134, Flareon ex PRE-14, Houndoom PRE-63,
  Teal Mask Ogerpon DRI-26, Hearthflame Mask Ogerpon DRI-44, Wellspring Mask Ogerpon DRI-67, Cornerstone Mask
  Ogerpon DRI-111, Whimsicott ex WHT-5, Cinderace MEG-28, Mega Gardevoir ex ASC-89, Terapagos ASC-178, Shaymin
  POR-3, Mega Floette ex CRI-35, Cherrim 30C-7, Azurill DLR-80. Each of these needs one more thing:
  - **"to this Pokémon"**: Okidogi ex SFA-36 (also "If you attached Energy to a Pokémon in this way"), Bewear
    SFA-53, Articuno JTG-32, Thundurus BLK-33, Exeggcute MEG-4, Cresselia PFL-39, Heliolisk ASC-64 (also "if you
    played Canari from your hand this turn"), Quilladin CRI-6, Deoxys CRI-31, Solgaleo 30C-105 (also "if this
    Pokémon is on your Bench"), Raikou ex DLR-33 (also an attack on the first turn), Darkrai DLR-63, Yanmega ex
    DRI-3 (also "when this Pokémon moves from your Bench to the Active Spot").
  - **Coin flips**: Energy Coin BLK-81 ("If both of them are heads"), Mega Audino ex ASC-172 ("For each heads"),
    Snorlax POR-63 and Pikachu 30C-42 ("up to the number of heads", to this Pokémon).
  - **"Your turn ends"**: Misty's Vitality PBL-80.
  - **Damage counters on the Pokémon that got the Energy**: Toxtricity PFL-68.
- **Several cards of different types found for the hand** (2): Energy Search Pro SSP-176, Eevee SFA-50.
  `of_different_types()` is only on `attach` so far, and with more than one card for the hand its description is
  not known: relevance would have to tell the ignored cards apart by type.
- **A Pokémon evolved with a card from the deck** (`evolve_from_deck(filter)`, built, #282: "a card that evolves
  from 1 of your Pokémon"). Written with it: Salvatore TEF-160. It completes the text of Duosion BLK-38. Each of
  these needs one more thing:
  - **"evolves from this Pokémon"**: Eevee TWM-135, Dwebble DRI-11, Team Rocket's Pupitar DRI-95, Misdreavus
    ASC-85, Sandshrew DLR-49; Exeggcute SSP-1 (also an attack on the first turn); Pidove TEF-133 (named cards,
    and "if this Pokémon's remaining HP is 30 or less").
  - **"For each of your Benched Pokémon"**, or up to 2 chosen: Vivillon SSP-7, Reuniclus BLK-39, Team Rocket's
    Nidorina DRI-115.
  - **With the rulebook's limits, then a Stage 2 onto the same Pokémon**: Grand Tree SCR-136.
  - **From the hand**: Phantump CRI-38.
- **Evolving on the turn a Pokémon was played** (`can_evolve_the_turn_played`,
  `can_evolve_on_your_first_turn_or_the_turn_played`, built, #282). Written with it: Forest of Vitality ASC-188,
  Eevee PRE-74, Shelmet WHT-8, Karrablast BLK-9, Luxio POR-27: every Standard card that says it. Eevee ex PRE-75
  is another rule: what may evolve from it.
- **Moving 1 Energy between your Pokémon** (`attach(AnotherPokemon, …)`, built, #168). Written with it: Energy
  Switch MEG-115. It completes the texts of Blissey ex TWM-134 and Mega Venusaur ex MEG-3 (Abilities). Each of
  these needs one more thing:
  - **From a given Pokémon** ("from this Pokémon", "from 1 of your Benched Pokémon"): Iron Treads TEF-118,
    Tornadus WHT-78, Frosmoth ASC-53, Dewgong POR-19.
  - **To this Pokémon**: Azumarill ex ASC-84.
  - **Several Energy**: N's Plan BLK-83, Delcatty TEF-131, Forretress DRI-140, Yanmega ex DRI-3,
    Kilowattrel SSP-67, Castform Sunny Form SSP-20; Iron Leaves ex TEF-25 (the one that is played, in 2 of the 50
    test decklists; it switches itself in first), Latios MEG-101 and Cobalion ex CRI-64 (both when a Pokémon moves
    from the Bench to the Active Spot).
  - **After a switch, between the two Pokémon that changed places**: Scramble Switch SSP-186, Zinnia's Trust
    DLR-103.
- **Cards leaving play** (`leaves_play`, built, #277). Written with it: Meowth ex POR-62, Chien-Pao
  SSP-56, Zeraora DRI-78, Mega Skarmory ex POR-55, Blowtorch PFL-86, Iono's Kilowattrel ASC-72, Scoop
  Up Cyclone PRE-128, Megaton Blower SSP-182, Zeraora TEF-57 (Strong Volt),
  Crushing Hammer POR-71, Darmanitan BLK-14, Duraludon PFL-74, Enhanced Hammer TWM-148. It completes these with no
  other word, most played first: Abra
  TWM-80 (the tests' example of an unsupported Ability); then, in none of the test decklists: Armarouge
  ex PR-SV-105, Deerling TEF-16, Gastly TEF-102, Monferno TWM-32, Lampent TWM-37, Cramorant TWM-58,
  Zapdos TWM-65, Hisuian Growlithe TWM-99, Glimmet TWM-108, Skarmory TWM-119, Rhydon SCR-75, Tauros
  SCR-112, Charcadet SSP-33, Armarouge SSP-34, Ceruledge SSP-35, Primeape SSP-99, Duraludon SSP-129,
  Durant JTG-14, Reshiram ex JTG-30, Larvitar JTG-80, Bombirdier JTG-101, Salamence ex JTG-114, Dipplin
  DRI-17, Ethan's Cyndaquil DRI-32, Team Rocket's Houndoom DRI-38, Blaziken DRI-42, Floatzel DRI-58,
  Steven's Claydol DRI-84, Marnie's Scraggy DRI-132, Accelgor WHT-9, Lampent WHT-17, Reshiram ex
  WHT-20, Ducklett WHT-25, Swanna WHT-26, Swoobat WHT-37, Volcanion MEG-25,
  Tinkatuff MEG-97, Charmander MEP-38, Tepig MEP-50, Fuecoco MEP-62, Drifblim MEP-6, Lokix PFL-10,
  Honchkrow PFL-58, Dustox ASC-15, Mega Charizard Y ex ASC-22, Salandit ASC-34,
  Croconaw ASC-42, Weavile ASC-45, Raichu ASC-56, Dartrix POR-11, Probopass POR-38, Braixen CRI-12,
  Emolga CRI-30, Trubbish CRI-56, Shieldon PBL-61, Rust Syndicate Grunt PBL-81, Pikachu 30C-51,
  Miraidon 30C-62, Koraidon 30C-86, Minior 30C-124, Heatmor DLR-24, Jolteon DLR-32, Sharpedo DLR-62.
- **A cost in play that isn't a card attached to the Pokémon itself** (`only_if` stops the build): Ange Floette
  CRI-75 ("only if you discard a Prism Tower in play").
- **A Tool and a Special Energy from the same Pokémon** (two `leaves_play` steps on one chosen Pokémon): Ruffian
  JTG-157.
- **"You may …. If you do, …"** (`you_may`, `.if_you_do`, built, #310). Written with it: Wellspring Mask Ogerpon
  ex PRE-27. Still a gap: "and have this attack do n more damage" (the printed damage, worked out before the
  step), and "If you do" after a step that isn't a discard from the hand or cards leaving this Pokémon.
  "You may discard 2 cards from your hand" with 1 in hand isn't offered, though by ruling 2031 it should be: no
  Standard card says it (cards.json, 2026-12-23).
- **"You may search your deck for …. Then, shuffle your deck." in an attack** (`you_may(search(…).then(shuffle_deck()))`,
  built, #307). Written with it: Talonflame ex DLR-88. It completes Noctowl TEF-127 with no other word.
- **An Ability used from the hand** (`.used_from_your_hand()`, built, #307). Written with it: Talonflame ex DLR-88.
  Still a gap: "if … your opponent has any Stage 2 Pokémon in play" (a condition on all the opponent's Pokémon),
  Klinklang SCR-101; "when you are setting up to play", Cinderace MEG-28.
- **"You may" in an attack**, cards not written yet, most played first: Metagross CRI-61 (also "Your opponent
  chooses the new Active Pokémon"), Unfezant TEF-135, Slowking PRE-19,
  Wooloo SCR-124, Mega Latias ex MEG-100, Drifloon 30C-73, Gholdengo SSP-131, Mega Manectric ex
  MEG-50, Dialga MEG-95, Mega Greninja ex CRI-22.
- **An attack's cost set while a card with a word in its name is in the opponent's discard pile**:
  Kyurem SFA-47 (Plasma Bane; Trifrost is `damage_to` and `leaves_play`).
- **"If a Stadium is in play, … more damage. Then, discard that Stadium"** (a condition of any
  Stadium): Chi-Yu TWM-39, Ting-Lu TWM-110, Mamoswine PFL-25, Mega Hawlucha ex ASC-116.
- **Values `leaves_play` doesn't take yet**: "Before doing damage, discard all Pokémon Tools from your
  opponent's Active Pokémon" (Seaking TWM-45, Mow Rotom SCR-8, Raticate POR-61, Zamazenta 30C-107, and
  more); a count of Energy **cards**, and damage "for
  each card you discarded in this way" (Scizor ex TEF-111, Heatran TWM-123, Galvantula WHT-34, Ethan's Magcargo
  ASC-24, Electivire DLR-31; from your Pokémon: Raging Bolt ex TEF-123, Mega Charizard X ex PFL-13; from your Benched
  Pokémon: Jolteon ex PRE-30, Team Rocket's Mewtwo ex ASC-79; a count of Energy **cards** too: Mega Diancie ex PFL-41,
  Sinistcha TWM-22 from your Pokémon); an Energy for each heads (Klawf JTG-90, Lugia ex PRE-82); every Benched Pokémon
  not chosen (Shiftry TEF-5).
- **Damage to the new Active Pokémon after a switch in the same attack**: Mawile TEF-112
  (`every(active_pokemon(…))` panics until this is a word).
- **Values `damage_to` doesn't take yet**: a count of the Energy attached to this Pokémon (Ferrothorn WHT-69) or of
  damage counters on the Pokémon hit (Team Rocket's Sneasel DRI-128); "isn't affected by any effects
  on those Pokémon" (Iron Crown ex TEF-81); "except this Pokémon" (Raichu TEF-52); the same Pokémon
  chosen more than once (Arboliva ex); a coin for each Pokémon (Mega Zygarde ex); "that has any
  Special Energy attached" (Mandibuzz PBL-50).
- **"takes less damage from attacks from your opponent's Pokémon"**: `damage_taken` counts for the
  attacks of either player, so it is wrong for these, which name whose attacks, as
  `prevent_damage_from_attacks` does, or which of them: Full Metal Lab TEF-148, Jasmine's Gaze
  SSP-178, Granite Cave DRI-166, Iron Defender MEG-118, Bouffalant SCR-119, Bronzong PRE-67, Steven's
  Carbink DRI-86, Klinklang BLK-63, Aurorus POR-24, Steelix DLR-52; of some kind only: Dewgong PFL-22,
  Sacred Charm PFL-93, Thick Scale ASC-211, Custom Vest DLR-91, Bronzong PBL-64.
- **Two cards from the hand played as one Stadium** ("You cannot play this card by itself. You must combine 2
  different Legendary Pyroduct from your hand to play as 1 Stadium card"): Legendary Pyroduct DLR-94 and DLR-95,
  the two halves. Its effect has its words (`no_abilities().to(each_pokemon_in_play().that(evolution_pokemon()))`);
  playing it doesn't: the engine plays one card, and `cards.json` has the two halves as prints of one card,
  without this rule in its text (the source leaves it out;
  [the printed card](https://pkmncards.com/card/legendary-pyroduct-delta-reign-dlr-094/)). Legendary Summit
  DLR-96 and DLR-97, and Legendary Trench DLR-98 and DLR-99, look like the same kind in the data (two prints in a row);
  their printed rule isn't checked yet. Their effects need words too.
- **"isn't affected by Resistance" alone**: Excadrill ex BLK-46 (Rock Tumble; Piercing Drill is
  `damage_to`).

Closed 2026-12-04 (words in `docs/engine.md`, "Words from card-gaps.md"): the evolve trigger,
a discard-pile search into the deck, one-of-each searches (no word: one search per kind),
the Stage, Evolution and Energy filters, draws for each Benched Pokémon or discarded card,
"up to n" discards, attaching from the discard pile, devolving, and Special Red Card's words.

Postponed (owner, 2026-12-23), each for a word that serves one or two cards: Boomerang Energy TWM-166 (a card
that returns after an attack's effect discards it), Brock's Scouting JTG-146 (up to 2 of one kind or 1 of
another in one search, chosen after the deck is seen), Phantump CRI-38 (evolving from the hand). Battle Cage
PFL-85 waits until the solver reads Knock Outs (#285). Mew ex 30C-66 (it has its Benched Pokémon's attacks)
needs a ticket of its own.

## Rules layer (needs a ruling or engine layer, not just a word)

Split by the M6b grill (2026-12-05): a card goes to M6b when any part touches costs, the
Active Spot, Abilities or lockouts; pure damage, prevention and prize cards wait for M8.

**M6b** (ticket in brackets; written once its layer lands, by the card-writer where possible):
- Mist Energy TEF-161 (01; prevention declared), Growing Grass Energy POR-86 (01; +20 HP declared)
- Nighttime Mine ASC-197, Air Balloon ASC-181 (02)
- Brave Bangle WHT-80 (03: supported, its damage declared)
- Flutter Mane PRE-43 (04; Hex Hurl built in M8 06), Psyduck ASC-39, Genesect SFA-40,
  Festival Grounds PRE-108, Tool Scrapper ASC-212 (04)
- Riolu ASC-112, Mega Lucario ex ASC-113 Mega Brave (05)
- Kieran PRE-113 (07)

**M8** (the engine parts card text needs, built before the card run; order and design in
`docs/engine.md`, "Knock Outs, prizes and attacks (M8)"; written as each layer lands):
- **Damage order, prevention**: Battle Cage PFL-85, Rabsca
  TEF-24 (Spherical Shield), Gladion's Final Battle PBL-77 (also a "last card in hand"
  condition, all that Cassiopeia SFA-56 needs: "You can use this card only when it is the last card in your hand"), Lillie's Clefairy ex ASC-76 (Fairy Zone is Weakness), Rellor TEF-23 (self-damage).
- **Knock Out queries and prizes**: Unfair Stamp TWM-165 (its card file is written in
  `solver/src/cards/twm/`, not registered; owner call, #138). The solver handles it
  (blocked for the turn without a Knock Out, an Item that shuffles the hand in and draws;
  tested through the test-only Knock Out Stamp Item TEST-55), but registered, Lucario node 44
  (playable there) goes past the tests' positions cap.
- **Damaged-by-an-attack triggers** (built, M8 08: Spiky Energy, Lucky Helmet, Punk Helmet):
  Handheld Fan TWM-150 still needs a word that moves an Energy from the Attacking Pokémon to
  1 of the opponent's Benched Pokémon.
- **Non-flat damage** (built, M8 04; new counts are new `DamageCount` arms): Dipplin PRE-10
  (20×), Rabsca TEF-24 (Psychic 10+), Lillie's Clefairy ex ASC-76 (Full Moon Rondo 20+).
- **Damage counters by effects** (built, M8 06): Flutter Mane PRE-43 (Hex Hurl), Alakazam
  MEG-56 (Powerful Hand and Psychic Draw; registering it moved Alakazam games' kept nodes,
  accepted by the owner with the tests' cap raised to 500,000).
- **A second attack** (built, M8 07): Festival Lead on Seaking PRE-21 and Goldeen PRE-20;
  Dipplin PRE-10 needs a Benched-Pokémon count for its non-flat damage.
