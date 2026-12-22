# The by-kind count

Every place the solver's rules (`solver/src/solver/`, but its tests) ask what kind a card is,
checked by `by_kind_count.rs` beside this file ([ADR 0009](../../docs/adr/0009-solver-pillars.md),
"How a session checks itself"). A place is a file, the function the read sits in, and the
read; the count is how many such reads the function makes. A read not listed fails the test:
judge the card by what its effect does on this board, or justify the read here. A listed read
that is gone fails too: lower the count or take the read out, so the list only shrinks.

The reads counted: `Kind::Pokemon`, `Kind::Energy`, `Kind::Trainer`, `is_tool`, `is_stadium`,
`is_supporter`, `is_basic_pokemon`, a Trainer's subtype (`.trainer`), and the card file's
variants that carry only the kind or whose script is ignored (`CardEffect::Tool`,
`CardEffect::Stadium`, `CardEffect::Item(_)`, ...). The engine and the card DSL read a card's
kind freely and are not counted, nor are tests and card files.

The list is a folding tree: group → file → function, each a folded `<details>` section whose
summary gives its counts (a place is one read in one function). A function's reads are its
items, `` - `read` (count): reason ``. The test checks every summary's counts against the
reads under it, so they can't drift.

<details>
<summary><b>A limit of the game</b> (148 places, 187 reads)</summary>

Reads that are a limit or a fact of the game (the turn's Supporter, attachment and Stadium play, Bench spots, Tool slots, a card's printed stage), the goal's own words, the card file's shape, or proposals the engine decides.

<details>
<summary><code>ceiling.rs</code> (3 places, 3 reads)</summary>

<details>
<summary><code>carried</code> (1 read)</summary>

- `is_basic_pokemon` (1): A Pokémon that isn't Basic comes into play only by evolving: the card's printed stage.

</details>

<details>
<summary><code>matches</code> (2 reads)</summary>

- `Kind::Energy` (1): The goal's own words: the Energy atom is any Energy card.
- `Kind::Pokemon` (1): The goal's own words: X is a Pokémon of the name the goal gives.

</details>

</details>

<details>
<summary><code>groups.rs</code> (1 place, 1 read)</summary>

<details>
<summary><code>ceiling_cap</code> (1 read)</summary>

- `Kind::Energy` (1): The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs.

</details>

</details>

<details>
<summary><code>inert.rs</code> (5 places, 7 reads)</summary>

<details>
<summary><code>of</code> (6 reads)</summary>

- `Kind::Energy` (1): An Energy card's only own effect is its attach trigger (read from the card file); one without is inert for an In hand goal.
- `Kind::Pokemon` (1): A Pokémon's own effect before the goal is checked is its Ability (read from the card file); attacks end the turn.
- `Kind::Trainer` (3): Dispatch: a Trainer's subtype picks which of the reads below applies.
- `is_supporter` (1): One Supporter a turn: the turn's Supporter is played or being played. A Supporter is inert once the turn's is spent.

</details>

<details>
<summary><code>supporter_spent_or_playing</code> (1 read)</summary>

- `is_supporter` (1): One Supporter a turn: the turn's Supporter is played or being played.

</details>

</details>

<details>
<summary><code>key.rs</code> (4 places, 4 reads)</summary>

<details>
<summary><code>class</code> (1 read)</summary>

- `is_basic_pokemon` (1): Irrelevant Basics are kept apart from other irrelevant cards: a Basic takes a Bench spot when played.

</details>

<details>
<summary><code>command</code> (2 reads)</summary>

- `is_stadium` (1): A Tool or Stadium stays in play once played; another card goes to the discard pile.
- `is_tool` (1): A Tool or Stadium stays in play once played; another card goes to the discard pile.

</details>

<details>
<summary><code>supporters_dead</code> (1 read)</summary>

- `is_supporter` (1): One Supporter a turn: the turn's Supporter is played or being played.

</details>

</details>

<details>
<summary><code>map/catalogue.rs</code> (1 place, 1 read)</summary>

<details>
<summary><code>of</code> (1 read)</summary>

- `is_supporter` (1): One Supporter a turn: a Supporter's script needs the turn's Supporter not played, the limit the engine checks by the same kind (owner, #170).

</details>

</details>

<details>
<summary><code>map/holes.rs</code> (8 places, 8 reads)</summary>

<details>
<summary><code>card</code> (2 reads)</summary>

- `CardEffect::Stadium` (1): The holes list sorts the card file's shape (`card!`'s keys, exhaustively, #199): which part of a card file a word is written in, never a judgment of a card on the board.
- `CardEffect::Tool` (1): The holes list sorts the card file's shape (`card!`'s keys, exhaustively, #199): which part of a card file a word is written in, never a judgment of a card on the board.

</details>

<details>
<summary><code>card_effect</code> (6 reads)</summary>

- `CardEffect::Energy(_)` (1): The holes list sorts the card file's shape (`card!`'s keys, exhaustively, #199): which part of a card file a word is written in, never a judgment of a card on the board.
- `CardEffect::Item(_)` (1): The holes list sorts the card file's shape (`card!`'s keys, exhaustively, #199): which part of a card file a word is written in, never a judgment of a card on the board.
- `CardEffect::Pokemon(_)` (1): The holes list sorts the card file's shape (`card!`'s keys, exhaustively, #199): which part of a card file a word is written in, never a judgment of a card on the board.
- `CardEffect::Stadium` (1): The holes list sorts the card file's shape (`card!`'s keys, exhaustively, #199): which part of a card file a word is written in, never a judgment of a card on the board.
- `CardEffect::Supporter(_)` (1): The holes list sorts the card file's shape (`card!`'s keys, exhaustively, #199): which part of a card file a word is written in, never a judgment of a card on the board.
- `CardEffect::Tool` (1): The holes list sorts the card file's shape (`card!`'s keys, exhaustively, #199): which part of a card file a word is written in, never a judgment of a card on the board.

</details>

</details>

<details>
<summary><code>map/holes/list.rs</code> (2 places, 2 reads)</summary>

<details>
<summary><code>words</code> (2 reads)</summary>

- `CardEffect::Stadium` (1): The holes list sorts the card file's shape (`card!`'s keys, exhaustively, #199): which part of a card file a word is written in, never a judgment of a card on the board.
- `CardEffect::Tool` (1): The holes list sorts the card file's shape (`card!`'s keys, exhaustively, #199): which part of a card file a word is written in, never a judgment of a card on the board.

</details>

</details>

<details>
<summary><code>mod.rs</code> (3 places, 3 reads)</summary>

<details>
<summary><code>has_basic</code> (1 read)</summary>

- `is_basic_pokemon` (1): Setup and mulligans: a hand with no Basic Pokémon is a mulligan.

</details>

<details>
<summary><code>holds_on</code> (1 read)</summary>

- `Kind::Energy` (1): The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs.

</details>

<details>
<summary><code>open_setup</code> (1 read)</summary>

- `is_basic_pokemon` (1): Setup and mulligans: a hand with no Basic Pokémon is a mulligan.

</details>

</details>

<details>
<summary><code>outs.rs</code> (10 places, 10 reads)</summary>

<details>
<summary><code>listed_outs</code> (1 read)</summary>

- `is_basic_pokemon` (1): A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot). A full Bench holds no more.

</details>

<details>
<summary><code>name_in_play</code> (1 read)</summary>

- `Kind::Pokemon` (1): An out's requirement of a name in play is a Pokémon's: only Pokémon are in play under a name a card reads.

</details>

<details>
<summary><code>required</code> (1 read)</summary>

- `is_basic_pokemon` (1): A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot). A full Bench holds no more.

</details>

<details>
<summary><code>usable_in_play_named</code> (5 reads)</summary>

- `CardEffect::Energy(_)` (1): The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand.
- `CardEffect::Item(_)` (1): The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand.
- `CardEffect::Stadium` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.
- `CardEffect::Supporter(_)` (1): The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand.
- `CardEffect::Tool` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.

</details>

<details>
<summary><code>usable_script_any_turn</code> (2 reads)</summary>

- `CardEffect::Stadium` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.
- `CardEffect::Tool` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.

</details>

</details>

<details>
<summary><code>pieces.rs</code> (1 place, 1 read)</summary>

<details>
<summary><code>goal_names</code> (1 read)</summary>

- `Kind::Energy` (1): The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs.

</details>

</details>

<details>
<summary><code>reach.rs</code> (12 places, 18 reads)</summary>

<details>
<summary><code>can_bring</code> (9 reads)</summary>

- `CardEffect::Energy(_)` (1): The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand.
- `CardEffect::Item(_)` (1): The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand.
- `CardEffect::Stadium` (3): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.
- `CardEffect::Supporter(_)` (1): The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand.
- `CardEffect::Tool` (3): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.

</details>

<details>
<summary><code>may_tell_apart</code> (1 read)</summary>

- `Kind::Energy` (1): The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs.

</details>

<details>
<summary><code>new</code> (4 reads)</summary>

- `CardEffect::Stadium` (2): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.
- `CardEffect::Tool` (2): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.

</details>

<details>
<summary><code>script_rank</code> (2 reads)</summary>

- `CardEffect::Stadium` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.
- `CardEffect::Tool` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.

</details>

<details>
<summary><code>scripts_of</code> (2 reads)</summary>

- `CardEffect::Stadium` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.
- `CardEffect::Tool` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.

</details>

</details>

<details>
<summary><code>relevance.rs</code> (17 places, 17 reads)</summary>

<details>
<summary><code>card</code> (4 reads)</summary>

- `Kind::Energy` (1): Any Energy card pays a Retreat Cost or an attack's cost: a rule of the game.
- `Kind::Pokemon` (1): A Pokémon's lasting effect works only while it is in play, so its being in play matters.
- `is_basic_pokemon` (1): A draw "for each" Benched Pokémon counts any Pokémon, and a Basic is what the player can Bench from the hand.
- `is_stadium` (1): Playing a Stadium discards the one in play: a rule of the game.

</details>

<details>
<summary><code>lasting_needs</code> (1 read)</summary>

- `is_tool` (1): The effect's own words: it works while a Pokémon Tool is attached.

</details>

<details>
<summary><code>may_come_into_play</code> (1 read)</summary>

- `is_basic_pokemon` (1): A Pokémon that isn't Basic comes into play only by evolving: the card's printed stage.

</details>

<details>
<summary><code>of</code> (2 reads)</summary>

- `CardEffect::Stadium` (1): The card file's shape: a Stadium has no script of its own; its use and what it watches are read from `stadium_use` and `when_benched`.
- `CardEffect::Tool` (1): The card file's shape: a Tool has no script; its lasting effects are read apart.

</details>

<details>
<summary><code>runs</code> (5 reads)</summary>

- `CardEffect::Energy(_)` (1): The card file's shape: after the turn's attachment, what attaching it does can't run.
- `CardEffect::Item(_)` (1): The card file's shape: no limit of the turn on it.
- `CardEffect::Stadium` (1): The card file's shape: no limit of the turn on what its text runs.
- `CardEffect::Supporter(_)` (1): The card file's shape: after the turn's Supporter, a Supporter's script can't run.
- `CardEffect::Tool` (1): The card file's shape: no limit of the turn on what its text runs.

</details>

<details>
<summary><code>turn</code> (2 reads)</summary>

- `is_supporter` (1): The turn's Supporter: one being played counts as played.
- `is_tool` (1): The Tools in play, whose lasting effects may be in the way (each judged by its effect).

</details>

<details>
<summary><code>wants_in_play</code> (1 read)</summary>

- `Kind::Pokemon` (1): The goal's own words: X in play is a Pokémon of the name the goal gives.

</details>

<details>
<summary><code>wants_outside_play</code> (1 read)</summary>

- `Kind::Pokemon` (1): The goal's own words: a Pokémon wanted in play is wanted elsewhere only to get there.

</details>

</details>

<details>
<summary><code>rules.rs</code> (11 places, 12 reads)</summary>

<details>
<summary><code>not_considered</code> (2 reads)</summary>

- `CardEffect::Stadium` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.
- `CardEffect::Tool` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.

</details>

<details>
<summary><code>requirement_play</code> (2 reads)</summary>

- `is_basic_pokemon` (2): A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot).

</details>

<details>
<summary><code>searches</code> (4 reads)</summary>

- `CardEffect::Item(_)` (1): Dispatch to the reading of the card's own effect for its kind (Item and Supporter scripts, read by effect below).
- `CardEffect::Stadium` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.
- `CardEffect::Supporter(_)` (1): Dispatch to the reading of the card's own effect for its kind (Item and Supporter scripts, read by effect below).
- `CardEffect::Tool` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.

</details>

<details>
<summary><code>searches_in_hand</code> (4 reads)</summary>

- `CardEffect::Item(_)` (1): Dispatch to the reading of the card's own effect for its kind (Item and Supporter scripts, read by effect below).
- `CardEffect::Stadium` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.
- `CardEffect::Supporter(_)` (1): Dispatch to the reading of the card's own effect for its kind (Item and Supporter scripts, read by effect below).
- `CardEffect::Tool` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.

</details>

</details>

<details>
<summary><code>rules/board.rs</code> (17 places, 25 reads)</summary>

<details>
<summary><code>accelerates</code> (1 read)</summary>

- `is_supporter` (1): One Supporter a turn: the turn's Supporter is played or being played.

</details>

<details>
<summary><code>attachment_uses</code> (2 reads)</summary>

- `Kind::Energy` (2): The turn's one attachment is of an Energy card.

</details>

<details>
<summary><code>bench_contested</code> (1 read)</summary>

- `is_basic_pokemon` (1): A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot).

</details>

<details>
<summary><code>bench_together</code> (1 read)</summary>

- `is_basic_pokemon` (1): A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot).

</details>

<details>
<summary><code>board_commands</code> (1 read)</summary>

- `is_basic_pokemon` (1): A Basic is benched from the hand, and Rare Candy evolves a Basic: the card's printed stage.

</details>

<details>
<summary><code>counted_energy</code> (1 read)</summary>

- `Kind::Energy` (1): The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs.

</details>

<details>
<summary><code>dead</code> (4 reads)</summary>

- `Kind::Energy` (2): The most the turn's one attachment can fill: an Energy card's units.
- `is_basic_pokemon` (2): A Basic is benched from the hand, and Rare Candy evolves a Basic: the card's printed stage.

</details>

<details>
<summary><code>is_x</code> (1 read)</summary>

- `Kind::Pokemon` (1): The goal's own words: X is a Pokémon of the name the goal gives.

</details>

<details>
<summary><code>of</code> (1 read)</summary>

- `Kind::Energy` (1): The Energy piece's cards: Energy cards with no attach trigger (one with a trigger is judged by its script).

</details>

<details>
<summary><code>off_plays</code> (5 reads)</summary>

- `Kind::Energy` (2): The turn's one attachment is of an Energy card.
- `is_stadium` (3): Proposes each Stadium (one replaces the Stadium in play, which may be what blocks); the engine decides whether its play turned something off.

</details>

<details>
<summary><code>one_active_spot</code> (1 read)</summary>

- `Kind::Pokemon` (1): The goal's own words: X is a Pokémon of the name the goal gives.

</details>

<details>
<summary><code>room_plays</code> (1 read)</summary>

- `is_basic_pokemon` (1): A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot).

</details>

<details>
<summary><code>stadium_play_kept_for_another</code> (2 reads)</summary>

- `is_stadium` (2): The turn's one Stadium play, and a Stadium of another name replaces the one in play.

</details>

<details>
<summary><code>stadiums_only</code> (2 reads)</summary>

- `is_stadium` (2): The goal's own words: an In play part naming Stadiums only is a Stadium in play.

</details>

<details>
<summary><code>switch_outs</code> (1 read)</summary>

- `Kind::Energy` (1): The turn's one attachment is of an Energy card. Attached to a Benched Pokémon, it pays the retreat back.

</details>

</details>

<details>
<summary><code>rules/piece_outs.rs</code> (12 places, 20 reads)</summary>

<details>
<summary><code>another_stadium_left</code> (1 read)</summary>

- `is_stadium` (1): The turn's one Stadium play, and a Stadium of another name replaces the one in play.

</details>

<details>
<summary><code>board_plays</code> (1 read)</summary>

- `is_stadium` (1): Proposes each Stadium (one replaces the Stadium in play, which may be what blocks); the engine decides whether its play turned something off.

</details>

<details>
<summary><code>piece_answer</code> (2 reads)</summary>

- `Kind::Pokemon` (2): The goal's own words: an In play part counts Pokémon (a Stadium part isn't answered yet).

</details>

<details>
<summary><code>pieces_tracked</code> (11 reads)</summary>

- `Kind::Energy` (4): The turn's one attachment is of an Energy card.
- `is_basic_pokemon` (1): Rare Candy is tracked when some card that can be X isn't Basic: the card's printed stage.
- `is_stadium` (4): Proposes each Stadium (one replaces the Stadium in play, which may be what blocks); the engine decides whether its play turned something off.
- `is_supporter` (1): One Supporter a turn: the turn's Supporter is played or being played.
- `is_tool` (1): A Tool in play may be what blocks; a card that discards Tools takes it off.

</details>

<details>
<summary><code>stadium_in_deck_may_help</code> (1 read)</summary>

- `is_stadium` (1): The turn's one Stadium play, and a Stadium of another name replaces the one in play.

</details>

<details>
<summary><code>way_answer</code> (4 reads)</summary>

- `Kind::Energy` (1): The turn's one attachment is of an Energy card.
- `is_basic_pokemon` (2): A Basic is benched from the hand, and Rare Candy evolves a Basic: the card's printed stage.
- `is_supporter` (1): One Supporter a turn: the turn's Supporter is played or being played.

</details>

</details>

<details>
<summary><code>rules/thin_costs.rs</code> (4 places, 7 reads)</summary>

<details>
<summary><code>thin_costs</code> (7 reads)</summary>

- `Kind::Energy` (1): A lower Retreat Cost keeps Energy cards from the discard pile: what a retreat discards.
- `Kind::Pokemon` (1): Only a Pokémon has attacks whose cost a card file may raise (`thin::lowers_for`).
- `is_stadium` (3): A Tool or Stadium stays in play once played; another card goes to the discard pile. A Stadium replaces the one in play (to the discard pile); the Tool slots and the turn's Stadium play are their own checks.
- `is_tool` (2): A Tool or Stadium stays in play once played; another card goes to the discard pile. The Tool slots are their own check.

</details>

</details>

<details>
<summary><code>rules/way_facts.rs</code> (6 places, 6 reads)</summary>

<details>
<summary><code>decklist_energy</code> (1 read)</summary>

- `Kind::Energy` (1): The turn's one attachment is of an Energy card.

</details>

<details>
<summary><code>has_a_way</code> (4 reads)</summary>

- `Kind::Energy` (1): Proposes only: every Energy card may be attached. A card a way can't use is a wasted proposal, never a wrong value.
- `Kind::Pokemon` (1): Proposes only: every Pokémon may be X or go into play. A card a way can't use is a wasted proposal, never a wrong value.
- `Kind::Trainer` (1): Dispatch to the reading of the card's own effect for its kind (a Trainer by what its script does).
- `is_stadium` (1): Proposes each Stadium (one replaces the Stadium in play, which may be what blocks); the engine decides whether its play turned something off.

</details>

<details>
<summary><code>short_printed</code> (1 read)</summary>

- `Kind::Energy` (1): The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs.

</details>

</details>

<details>
<summary><code>sure_outs.rs</code> (14 places, 22 reads)</summary>

<details>
<summary><code>cap</code> (5 reads)</summary>

- `.trainer` (1): Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none.
- `Kind::Energy` (1): Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none.
- `is_basic_pokemon` (1): Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none.
- `is_stadium` (1): Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none.
- `is_tool` (1): Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none.

</details>

<details>
<summary><code>draw_groups_for</code> (11 reads)</summary>

- `CardEffect::Stadium` (5): The turn's one Stadium play: a Stadium thin counts against it, and with two Stadiums which one a hand holds can change the line, so each is tracked. Whether its play is free is read from the card file (`thin::free_effect`).
- `CardEffect::Tool` (4): The Tool slots: a Pokémon holds as many Tools as its tool limit. Whether a Tool's play is free is read from its card file (`thin::free_effect`).
- `Kind::Energy` (1): What a retreat discards and a recovery could take back: Energy cards.
- `is_supporter` (1): One Supporter a turn: the turn's Supporter is played or being played.

</details>

<details>
<summary><code>playable_before_a_shuffle</code> (5 reads)</summary>

- `Kind::Energy` (1): Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none.
- `is_basic_pokemon` (1): Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none.
- `is_stadium` (1): Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none.
- `is_tool` (2): Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none.

</details>

<details>
<summary><code>thinners</code> (1 read)</summary>

- `is_supporter` (1): One Supporter a turn: the turn's Supporter is played or being played.

</details>

</details>

<details>
<summary><code>thin.rs</code> (15 places, 18 reads)</summary>

<details>
<summary><code>another_stadium_way</code> (1 read)</summary>

- `is_stadium` (1): The turn's one Stadium play, and a Stadium of another name replaces the one in play.

</details>

<details>
<summary><code>one_a_turn</code> (1 read)</summary>

- `is_supporter` (1): One Supporter a turn: of two shuffle-and-draw Supporters only one can be played this turn, where an Item can be played beside the other (#138).

</details>

<details>
<summary><code>free_effect</code> (2 reads)</summary>

- `CardEffect::Stadium` (1): The card file's shape: only a Tool's or Stadium's file holds continuous effects to read.
- `CardEffect::Tool` (1): The card file's shape: only a Tool's or Stadium's file holds continuous effects to read.

</details>

<details>
<summary><code>free_play</code> (8 reads)</summary>

- `.trainer` (1): A play from the hand that is no Item, Tool or Stadium is a Supporter, and spends the turn's one Supporter: never a free thin.
- `CardEffect::Stadium` (1): The turn's one Stadium play, and a Stadium of another name replaces the one in play. Its cost to the ways is read by the engine (`thin_costs`).
- `CardEffect::Tool` (2): The Tool slots: a Pokémon holds as many Tools as its tool limit. Its cost to the ways is read by the engine (`thin_costs`) and its file (`plays_to_no_effect`).
- `Kind::Energy` (1): The turn's one attachment is of an Energy card.
- `is_stadium` (2): The turn's one Stadium play, and a Stadium of another name replaces the one in play. Its cost to the ways is read by the engine (`thin_costs`).
- `is_tool` (1): A play from the hand that is no Item, Tool or Stadium is a Supporter, and spends the turn's one Supporter: never a free thin.

</details>

<details>
<summary><code>known</code> (1 read)</summary>

- `is_basic_pokemon` (1): Owner ruling, 2026-12-10 (#118): a Basic whose only unsupported parts are attacks is known to bench.

</details>

<details>
<summary><code>plays_to_no_effect</code> (2 reads)</summary>

- `CardEffect::Stadium` (1): The card file's shape: only a Tool's or Stadium's file holds continuous effects to read.
- `CardEffect::Tool` (1): The card file's shape: only a Tool's or Stadium's file holds continuous effects to read.

</details>

<details>
<summary><code>room_left</code> (1 read)</summary>

- `is_basic_pokemon` (1): A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot).

</details>

<details>
<summary><code>tool_slots_kept</code> (2 reads)</summary>

- `is_tool` (2): The Tool slots: a Pokémon holds as many Tools as its tool limit.

</details>

</details>

<details>
<summary><code>usable.rs</code> (2 places, 2 reads)</summary>

<details>
<summary><code>uses</code> (2 reads)</summary>

- `CardEffect::Stadium` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.
- `CardEffect::Tool` (1): The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match.

</details>

</details>

</details>

<details>
<summary><b>Needs the owner's judgment</b> (16 places, 16 reads)</summary>

Reads that stand in for "what does this card do". Each says what the code decides and what judging by effect would mean.

<details>
<summary><code>inert.rs</code> (3 places, 3 reads)</summary>

<details>
<summary><code>of</code> (3 reads)</summary>

- `.trainer` (1): Decides: an Item with no card file is inert (an Item with one is judged by its script). By effect: "no card file" means unknown, so judge only cards whose play is known (`thin::known`); an Item with no effect text has nothing to read.
- `is_stadium` (1): Decides: a Stadium is inert for an In hand goal whenever the goal's cards have carriers and nothing recovers from the discard pile, without reading the Stadium's card file. By effect: read its continuous effects (as `thin::plays_to_no_effect` does) and call it inert only when none changes what a way of the goal reads.
- `is_tool` (1): Decides: a Tool (as an Item) with no card file is inert, and a Tool with a card file is never inert, whatever its effects. By effect: a Tool is inert when its continuous effects change nothing the goal reads (`thin::free_effect`), with or without a file.

</details>

</details>

<details>
<summary><code>key.rs</code> (2 places, 2 reads)</summary>

<details>
<summary><code>class</code> (2 reads)</summary>

- `.trainer` (1): Decides: Items with no card file are all alike, Supporters with no card file are all alike, and every Supporter with a card file is alike with every other once the turn's Supporter is played. The last is the one-Supporter limit; the first two treat a card with no file as doing nothing. By effect: cards are alike when their plays do the same on this board; a card whose play is unknown is alike with none.
- `Kind::Trainer` (1): Decides: only a Trainer can be alike with other cards (see `.trainer`). By effect: any two cards whose plays do the same on this board are alike, whatever their kind.

</details>

</details>

<details>
<summary><code>reach.rs</code> (3 places, 3 reads)</summary>

<details>
<summary><code>dominated</code> (2 reads)</summary>

- `.trainer` (1): Decides: playing an Item or a Tool with no card file that the goal doesn't name is dominated (it can't do better than the player's other commands). By effect: dominated when the play is known to change nothing a way reads; a card with no file is unknown, and a Tool's play may change the board (slots, continuous effects).
- `is_tool` (1): See `.trainer` in `dominated`: the same rule, for a Tool.

</details>

<details>
<summary><code>hint</code> (1 read)</summary>

- `Kind::Pokemon` (1): Decides: in the search's order, a Pokémon whose card file brings nothing ranks above other such cards. Order only, never a value. By effect: rank by what the play does (benching makes room for Abilities and evolutions).

</details>

</details>

<details>
<summary><code>rules.rs</code> (2 places, 2 reads)</summary>

<details>
<summary><code>searches</code> (1 read)</summary>

- `CardEffect::Energy(_)` (1): Decides: an Energy card's attach trigger is never a search from the hand, even if its script searches. By effect: read the attach trigger's script like an Item's, used through the turn's attachment.

</details>

<details>
<summary><code>searches_in_hand</code> (1 read)</summary>

- `CardEffect::Energy(_)` (1): See `searches`: the same rule.

</details>

</details>

<details>
<summary><code>rules/way_facts.rs</code> (6 places, 6 reads)</summary>

<details>
<summary><code>attaches</code> (1 read)</summary>

- `Kind::Energy` (1): Decides: an Energy card never attaches Energy by its effect, even when its attach trigger's script does. By effect: read the attach trigger's script like any other, used through the turn's attachment.

</details>

<details>
<summary><code>deck_searches</code> (1 read)</summary>

- `Kind::Energy` (1): Decides: an Energy card never searches the deck by its effect, even when its attach trigger's script does. By effect: read the attach trigger's script like any other, used through the turn's attachment.

</details>

<details>
<summary><code>discard_searches</code> (1 read)</summary>

- `Kind::Energy` (1): Decides: an Energy card never searches the discard pile by its effect, even when its attach trigger's script does. By effect: read the attach trigger's script like any other, used through the turn's attachment.

</details>

<details>
<summary><code>discards_tools</code> (1 read)</summary>

- `Kind::Trainer` (1): Decides: only a Trainer discards Tools; a Pokémon's Ability (or an attach trigger) whose script does the same isn't counted, though `turn_scripts` reads it. By effect: any card whose script discards Tools, used the way its kind is used.

</details>

<details>
<summary><code>rare_candy</code> (1 read)</summary>

- `Kind::Trainer` (1): Decides: only a Trainer evolves a Basic straight to a Stage 2; a Pokémon's Ability (or an attach trigger) whose script does the same isn't counted, though `turn_scripts` reads it. By effect: any card whose script evolves a Basic straight to a Stage 2, used the way its kind is used.

</details>

<details>
<summary><code>switching</code> (1 read)</summary>

- `Kind::Trainer` (1): Decides: only a Trainer switches the Active; a Pokémon's Ability (or an attach trigger) whose script does the same isn't counted, though `turn_scripts` reads it. By effect: any card whose script switches the Active, used the way its kind is used.

</details>

</details>

</details>
