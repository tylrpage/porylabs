# The holes list

Every word of the card DSL, as card files write it (the `card!` keys and every `pub fn` of
`solver/src/cards/dsl.rs`), with how the map of ways reads it today ([ADR 0009](../../../../docs/adr/0009-solver-pillars.md),
pillar 8, "The holes list"; [ADR 0013](../../../../docs/adr/0013-the-map-reads-plays.md)). Written by the test in
`holes/list.rs` from the sorting in `holes.rs` beside this file: don't edit it by hand. The test
fails when this file is stale or a public word of the DSL has no row.

Each row is a value of the word's fields (none when it has one), and its sort:

- **read**, as what: a move, a need, a limit, a change to a piece the engine judges, an
  amount, a filter, steps (the shape of a script), a place;
- **not read yet**, a hole: what is missing, for those values, and where the answer names it:
  *for the decklist* (the map can't see the line anywhere: a decklist with the word in a part
  played this turn counts a case not judged yet at the root, and the ceiling is the goal's,
  #180), *where a line meets it* (the way is on the map and is not judged yet there, #198), or
  *by the word it is in* (a condition, a rule of the game);
- **nothing the map needs**, and why: it changes nothing a piece or a way is about.

Where a word is played from is its source's: an attack ends the turn and a damaged trigger
fires during the opponent's turn, so the holes in them name nothing for a decklist.

Today: 164 words: 48 with a hole, 64 read, 52 nothing the map needs.

<details>
<summary><b>The card (<code>card!</code>)</b> (20 words: 1 with a hole, 9 read, 10 nothing the map needs)</summary>

The keys of a card file: what kind of play each part of the card is.

<details>
<summary><code>ability</code>: read</summary>

- read as steps: a Pokémon's Ability and attacks, each sorted by its words

</details>

<details>
<summary><code>any_players</code>: nothing the map needs</summary>

- nothing the map needs: fires by itself on a Pokémon put onto a Bench while the card is in play: never a way to a piece; its script's words are sorted where they are written

</details>

<details>
<summary><code>attack</code>: nothing the map needs</summary>

- nothing the map needs: an attack ends the turn: never a way this turn (the source's reason); its words are sorted where they are written

</details>

<details>
<summary><code>continuous</code>: read</summary>

- read as a change to a piece the engine judges: its continuous effects, each sorted by its word; the engine applies them on a copy

</details>

<details>
<summary><code>during_their_turn</code>: nothing the map needs</summary>

- nothing the map needs: fires by itself on a Pokémon put onto a Bench while the card is in play: never a way to a piece; its script's words are sorted where they are written

</details>

<details>
<summary><code>energy</code>: read</summary>

- `energy:` in `card!`: read as a change to a piece the engine judges: what it provides while attached, and its attach trigger
- `energy()`, a filter: read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>if_holder</code>: nothing the map needs</summary>

- nothing the map needs: fires when the holder is damaged by the opponent's attack: never during the player's turn

</details>

<details>
<summary><code>item</code>: read</summary>

- `item:` in `card!`: read as a need: a Trainer played from the hand: its ways need it in the hand
- `item()`, a filter: read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>name</code>: nothing the map needs</summary>

- nothing the map needs: the card's identity: a way's card is read by its print from the card data

</details>

<details>
<summary><code>once_during_each_players_turn</code>: read</summary>

- read as a need: used while it is the Stadium in play: the way needs it there and the Stadium not used this turn

</details>

<details>
<summary><code>onto</code>: not read yet</summary>

- **not read yet** (named where a line meets it): its condition on the Pokémon it is attached to (`onto`) isn't a piece of the way: a trigger that wouldn't fire there is not judged yet where a line meets it

</details>

<details>
<summary><code>print</code>: nothing the map needs</summary>

- nothing the map needs: the card's identity: a way's card is read by its print from the card data

</details>

<details>
<summary><code>put_onto_bench</code>: nothing the map needs</summary>

- nothing the map needs: fires by itself on a Pokémon put onto a Bench while the card is in play: never a way to a piece; its script's words are sorted where they are written

</details>

<details>
<summary><code>review</code>: nothing the map needs</summary>

- nothing the map needs: the card's identity: a way's card is read by its print from the card data

</details>

<details>
<summary><code>stadium</code>: read</summary>

- read as a move: played into play by the game's Stadium action

</details>

<details>
<summary><code>supporter</code>: read</summary>

- `supporter:` in `card!`: read as a limit: a Trainer played from the hand, one Supporter a turn: its ways need it in the hand and no Supporter played (`SupporterNotPlayed`)
- `supporter()`, a filter: read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>tool</code>: read</summary>

- read as a move: played onto a Pokémon by the game's Tool action

</details>

<details>
<summary><code>when_attached_from_hand</code>: read</summary>

- read as a need: fired by the turn's attachment of the card from the hand: the way needs it in the hand and the attachment not used

</details>

<details>
<summary><code>when_damaged_by_an_attack</code>: nothing the map needs</summary>

- nothing the map needs: fires when the holder is damaged by the opponent's attack: never during the player's turn

</details>

<details>
<summary><code>whenever_put_onto_bench</code>: nothing the map needs</summary>

- nothing the map needs: fires by itself on a Pokémon put onto a Bench while the card is in play: never a way to a piece; its script's words are sorted where they are written

</details>

</details>

<details>
<summary><b>Scripts and Abilities</b> (17 words: 6 with a hole, 6 read, 5 nothing the map needs)</summary>

The shape of a script or an Ability: its conditions, costs, steps, limits and triggers.

<details>
<summary><code>choose_one</code>: read</summary>

- read as steps: each mode's steps read as their own entry

</details>

<details>
<summary><code>does_nothing_unless</code>: nothing the map needs</summary>

- nothing the map needs: whether an attack does anything: no piece is about attacks

</details>

<details>
<summary><code>flip_a_coin</code>: read</summary>

- read as steps: a chance step on the way; heads' effect read as the play's

</details>

<details>
<summary><code>if_heads</code>: read</summary>

- read as steps: a chance step on the way; heads' effect read as the play's

</details>

<details>
<summary><code>knocks_out_itself</code>: nothing the map needs</summary>

- nothing the map needs: a mark another card's restriction reads (Damp): the engine's (pillar 3); the Knock Out isn't a step yet

</details>

<details>
<summary><code>may</code>: not read yet</summary>

- **not read yet** (named where a line meets it): "you may" on an Ability that fires on its own: part of that Ability's hole

</details>

<details>
<summary><code>not_affected_by_effects_on_opponents_active</code>: nothing the map needs</summary>

- nothing the map needs: damage: no piece is about damage

</details>

<details>
<summary><code>not_affected_by_weakness_or_resistance</code>: nothing the map needs</summary>

- nothing the map needs: damage: no piece is about damage

</details>

<details>
<summary><code>once_per_turn</code>: read</summary>

- once a turn: read as a limit: once a turn per Pokémon: the way needs one of the print that hasn't used it (`AbilityUnused`)
- an Ability without it: read as a need: used as a command: the way needs a Pokémon of the print in play

</details>

<details>
<summary><code>only_if</code>: not read yet</summary>

- **not read yet** (named where a line meets it): a cost (`only_if`) is read as a way of its own, not as what the play needs: a play refused for it is not judged yet where a line meets it (#198)

</details>

<details>
<summary><code>only_one_per_turn_named</code>: read</summary>

- read as a limit: one Ability with this in its name a turn, for the player (`NamedAbilityNotUsed`)

</details>

<details>
<summary><code>provided</code>: not read yet</summary>

- **not read yet** (named where a line meets it): a play's condition (`provided`) isn't a need of its ways: a play refused for it is not judged yet where a line meets it (#198)

</details>

<details>
<summary><code>then</code>: read</summary>

- on an effect or a script: read as steps: the steps, run in order, each read on its own

</details>

<details>
<summary><code>usable_on_your_first_turn_going_first</code>: nothing the map needs</summary>

- nothing the map needs: the first turn going first: a fact of the turn the engine checks, which no play changes

</details>

<details>
<summary><code>when</code>: not read yet for some values</summary>

- `when(condition, effect)`, the effect read or a hole: **not read yet** (named for the decklist): the condition of a `when` isn't a need of the effect inside it: no way makes it hold first
- `when(condition, effect)`, the effect nothing the map needs: nothing the map needs: its effect is nothing the map needs, so its condition isn't either
- `.when(condition)` on a continuous effect: read as a change to a piece the engine judges: a condition on the board, applied by the engine on a copy: any card put into play may make it hold (`WordFilter`)
- `.when(filter)` on what an Energy provides: read as a change to a piece the engine judges: what an attached Energy pays, counted by the engine toward the Retreat Cost paid

</details>

<details>
<summary><code>when_played_from_hand_to_bench</code>: not read yet</summary>

- **not read yet** (named where a line meets it): an Ability that fires on its own: the play that fires it isn't proposed with it, so its way is not judged yet where a line meets it (`Unjudged::Triggered`)

</details>

<details>
<summary><code>when_played_from_hand_to_evolve</code>: not read yet</summary>

- **not read yet** (named where a line meets it): an Ability that fires on its own: the play that fires it isn't proposed with it, so its way is not judged yet where a line meets it (`Unjudged::Triggered`)

</details>

</details>

<details>
<summary><b>Moves of cards</b> (25 words: 14 with a hole, 7 read, 4 nothing the map needs)</summary>

The effects that move cards, or would.

<details>
<summary><code>attach</code>: not read yet for some values</summary>

- `Hand` to `Hand`, `Hand` to `Deck`, `Hand` to `Discard`, `Hand` to `Bench`, `Deck` to `Hand`, `Deck` to `Deck`, `Deck` to `Discard`, `Deck` to `Bench`, `Discard` to `Hand`, `Discard` to `Deck`, `Discard` to `Discard`, `Bench` to `Hand`, `Bench` to `Deck`, `Bench` to `Discard`, `Bench` to `Bench`: **not read yet** (named for the decklist): an attachment from somewhere other than the discard pile, or to the Active
- `Discard` to `Bench`: read as a move: a card from the discard pile onto a Benched Pokémon

</details>

<details>
<summary><code>devolve</code>: not read yet</summary>

- **not read yet** (named for the decklist): Evolution cards from a Pokémon in play into the hand

</details>

<details>
<summary><code>discard</code>: not read yet for some values</summary>

- from `Hand`: read as a move: the chosen cards from the hand to the discard pile
- from `Deck`, from `DeckTop`, from `DeckBottom`, from `Active`, from `Bench`, from `Discard`, from `Prizes`, from `LostZone`, from `Stadium`, from `Pending`, from `Stack`, from `Attached`: **not read yet** (named for the decklist): a discard from somewhere other than the hand

</details>

<details>
<summary><code>discard_tools_in_play</code>: read</summary>

- read as a move: the chosen Pokémon Tools of the player's, from their Pokémon in play to the discard pile (the opponent's are their side's)

</details>

<details>
<summary><code>discard_your_hand</code>: read</summary>

- read as a move: the chosen cards from the hand to the discard pile

</details>

<details>
<summary><code>draw</code>: read</summary>

- read as a move: cards from the deck to the hand, whichever come off it (the opponent's draw, `each_player`, is their side's)

</details>

<details>
<summary><code>draw_until</code>: not read yet</summary>

- **not read yet** (named for the decklist): an amount that reads the hand's size (`draw_until`): a play that changes it for a bigger draw serves no way (#160)

</details>

<details>
<summary><code>during_this_turn</code>: not read yet for some values</summary>

- `attack_cost(…)` on the player's side: nothing the map needs: an attack's cost: no piece is about attacks
- `attack_cost(…)` on the opponent's, `retreat_cost(…)` on the opponent's, `damage_done(…)` on the opponent's, `damage_taken(…)` on the opponent's, `prevent_damage_from_attacks(…)` on the opponent's, `prevent_all_damage_from_attacks(…)` on the opponent's, `prevent_effects_of_attacks(…)` on the opponent's, `attack_twice(…)` on the opponent's, `hp(…)` on the opponent's, `weakness(…)` on the opponent's, `resistance(…)` on the opponent's, `prize_cards(…)` on the opponent's, `no_abilities(…)` on the opponent's, `no_abilities_except(…)` on the opponent's, `no_knock_out_itself_abilities(…)` on the opponent's, `cant_play_ace_spec(…)` on the opponent's, `no_special_conditions(…)` on the opponent's: nothing the map needs: only the opponent's cards: no piece is about the opponent's side
- `retreat_cost(…)` on the player's side: **not read yet** (named for the decklist): a Retreat Cost changed for the rest of the turn
- `damage_done(…)` on the player's side, `damage_taken(…)` on the player's side, `hp(…)` on the player's side: nothing the map needs: damage or HP: no piece is about either
- `prevent_damage_from_attacks(…)` on the player's side, `prevent_all_damage_from_attacks(…)` on the player's side, `prevent_effects_of_attacks(…)` on the player's side, `attack_twice(…)` on the player's side: nothing the map needs: an attack's damage or use: no piece is about attacks
- `weakness(…)` on the player's side, `resistance(…)` on the player's side: nothing the map needs: damage: no piece is about damage
- `prize_cards(…)` on the player's side: nothing the map needs: the Prize cards a Knock Out gives: no piece is about them
- `no_abilities(…)` on the player's side, `no_abilities_except(…)` on the player's side: **not read yet** (named for the decklist): Abilities removed for the rest of the turn: a change to the Retreat Cost paid the map can't put on a copy yet
- `no_knock_out_itself_abilities(…)` on the player's side, `cant_play_ace_spec(…)` on the player's side, `no_special_conditions(…)` on the player's side: nothing the map needs: what it stops or lifts is another card's effect on a play: the engine's, and a refused play drops the line (pillar 3)

</details>

<details>
<summary><code>each_player</code>: not read yet for some values</summary>

- on a draw: read as a move: cards from the deck to the hand, whichever come off it (the opponent's draw, `each_player`, is their side's)
- on a shuffle of the hand: **not read yet** (named for the decklist): the hand shuffled into the deck

</details>

<details>
<summary><code>evolve_skipping_stage_1</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Stage 2 from the hand evolving a Basic, skipping the Stage 1

</details>

<details>
<summary><code>for_each</code>: not read yet</summary>

- `opponents_benched_pokemon()`: **not read yet** (named for the decklist): a draw for each card at a place (a Bench): an amount that reads the size of a place, so a play that changes it for a bigger draw serves no way (#160)
- `card_discarded()`: **not read yet** (named for the decklist): a draw for each card an earlier step discarded: an amount counted from an earlier step's result, whose cards aren't a need of the draw

</details>

<details>
<summary><code>hand_to_bottom_of_deck</code>: not read yet for some values</summary>

- `Yours`: **not read yet** (named for the decklist): the hand put on the bottom of the deck
- `Opponents`: nothing the map needs: only the opponent's cards: no piece is about the opponent's side

</details>

<details>
<summary><code>instead</code>: not read yet</summary>

- **not read yet** (named for the decklist): a draw with an amount under a condition (`instead`): no way makes the condition hold first

</details>

<details>
<summary><code>move_between_your_pokemon</code>: not read yet</summary>

- **not read yet** (named for the decklist): a card moved between two Benched Pokémon (read from a Benched Pokémon to the Active and back)

</details>

<details>
<summary><code>of</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>of_active</code>: read</summary>

- read as a need: an Active of a kind (`of_active`): the way needs one in the Active Spot

</details>

<details>
<summary><code>opponent_draws</code>: nothing the map needs</summary>

- nothing the map needs: only the opponent's cards: no piece is about the opponent's side

</details>

<details>
<summary><code>reveal</code>: nothing the map needs</summary>

- nothing the map needs: what the opponent sees: no piece is about it

</details>

<details>
<summary><code>search</code>: read</summary>

- `Hand` to `Hand`, `Hand` to `Deck`, `Hand` to `Discard`, `Hand` to `Bench`, `Deck` to `Hand`, `Deck` to `Deck`, `Deck` to `Discard`, `Deck` to `Bench`, `Discard` to `Hand`, `Discard` to `Deck`, `Discard` to `Discard`, `Discard` to `Bench`, `Bench` to `Hand`, `Bench` to `Deck`, `Bench` to `Discard`, `Bench` to `Bench`: read as a move: the chosen cards from where it looks to where it puts them

</details>

<details>
<summary><code>shuffle_deck</code>: nothing the map needs</summary>

- nothing the map needs: the deck's order: the map reads the deck as one pool

</details>

<details>
<summary><code>shuffle_hand_into_deck</code>: not read yet</summary>

- **not read yet** (named for the decklist): the hand shuffled into the deck

</details>

<details>
<summary><code>shuffle_this_pokemon_into_deck</code>: not read yet</summary>

- **not read yet** (named for the decklist): the cards attached to the Pokémon, shuffled into the deck with it (the Pokémon is read)

</details>

<details>
<summary><code>switch_active</code>: read</summary>

- read as a move: a Benched Pokémon to the Active Spot and the Active to the Bench, each through its filter; an Active of a kind is a need

</details>

<details>
<summary><code>switch_in_opponents_benched</code>: nothing the map needs</summary>

- nothing the map needs: only the opponent's cards: no piece is about the opponent's side

</details>

<details>
<summary><code>unclassified</code>: not read yet</summary>

- **not read yet** (named for the decklist): an effect of a kind not classified

</details>

</details>

<details>
<summary><b>Amounts</b> (9 words: 2 with a hole, 3 read, 4 nothing the map needs)</summary>

How many cards a step takes, or what an amount counts.

<details>
<summary><code>any_number</code>: read</summary>

- read as an amount: between a minimum and a maximum, asked by the engine as it runs the play; a way serves a piece of one card

</details>

<details>
<summary><code>card_discarded</code>: not read yet</summary>

- **not read yet** (named for the decklist): a draw for each card an earlier step discarded: an amount counted from an earlier step's result, whose cards aren't a need of the draw

</details>

<details>
<summary><code>cards_in_your_hand</code>: nothing the map needs</summary>

- nothing the map needs: an amount of damage: no piece is about damage

</details>

<details>
<summary><code>coin_heads</code>: nothing the map needs</summary>

- nothing the map needs: coin flips for an amount of damage: no piece is about damage

</details>

<details>
<summary><code>exactly</code>: read</summary>

- read as an amount: between a minimum and a maximum, asked by the engine as it runs the play; a way serves a piece of one card

</details>

<details>
<summary><code>heads_until_tails</code>: nothing the map needs</summary>

- nothing the map needs: coin flips for an amount of damage: no piece is about damage

</details>

<details>
<summary><code>opponents_benched_pokemon</code>: not read yet</summary>

- **not read yet** (named for the decklist): a draw for each card at a place (a Bench): an amount that reads the size of a place, so a play that changes it for a bigger draw serves no way (#160)

</details>

<details>
<summary><code>prize_cards_your_opponent_took</code>: nothing the map needs</summary>

- nothing the map needs: an amount of damage: no piece is about damage

</details>

<details>
<summary><code>up_to</code>: read</summary>

- read as an amount: between a minimum and a maximum, asked by the engine as it runs the play; a way serves a piece of one card

</details>

</details>

<details>
<summary><b>Conditions</b> (12 words: 12 with a hole, 0 read, 0 nothing the map needs)</summary>

What a `provided`, a `when`, an `instead` or a continuous effect's `.when` checks.

<details>
<summary><code>drew_any</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>in_play_named</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>knocked_out_during_opponents_last_turn</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>on_bench</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>opponent_has_prizes</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>opponent_has_prizes_at_most</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>prizes_remaining</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>put_any_in_deck</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>stadium_in_play</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>this_pokemon_has_energy</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>this_pokemon_is_active</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

<details>
<summary><code>you_switched</code>: not read yet</summary>

- **not read yet** (named by the word it is in): a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is written in says (`provided`: where met; `when`, `instead`: for the decklist)

</details>

</details>

<details>
<summary><b>Filters</b> (18 words: 0 with a hole, 18 read, 0 nothing the map needs)</summary>

Which cards a step takes or a piece counts.

<details>
<summary><code>ancient</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>any_card</code>: read</summary>

- read as a filter: every card passes

</details>

<details>
<summary><code>basic_energy</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>basic_pokemon</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)
- read as a filter: a Pokémon card's printed stage

</details>

<details>
<summary><code>evolution_pokemon</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>ex</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>except_named</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>hp_at_most</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>not_of_type</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>of_stage</code>: read</summary>

- `Stage1`, `Stage2`: read as a filter: a Pokémon card's printed stage

</details>

<details>
<summary><code>of_trainer</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>of_type</code>: read</summary>

- `Grass`, `Fire`, `Water`, `Lightning`, `Psychic`, `Fighting`, `Darkness`, `Metal`, `Dragon`, `Colorless`: read as a filter: a type of the card data: a Pokémon's, or what an Energy provides

</details>

<details>
<summary><code>or</code>: read</summary>

- read as a filter: either filter passes

</details>

<details>
<summary><code>pokemon</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>pokemon_tool</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>stadium_card</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>tera</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

<details>
<summary><code>without_rule_box</code>: read</summary>

- read as a filter: a property of the card data a piece's cards are narrowed by (`Group::and`)

</details>

</details>

<details>
<summary><b>Damage, Special Conditions and the next turn</b> (24 words: 13 with a hole, 0 read, 11 nothing the map needs)</summary>

What an attack or an effect does to Pokémon rather than to where cards are.

<details>
<summary><code>active_pokemon</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>benched_pokemon</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>damage_counters</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>damage_counters_for_each</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>damage_for_each</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>defending_cant_attack_next_turn</code>: nothing the map needs</summary>

- nothing the map needs: only the opponent's cards: no piece is about the opponent's side

</details>

<details>
<summary><code>defending_cant_retreat_next_turn</code>: nothing the map needs</summary>

- nothing the map needs: only the opponent's cards: no piece is about the opponent's side

</details>

<details>
<summary><code>during_opponents_next_turn</code>: nothing the map needs</summary>

- nothing the map needs: in force during a later turn, not this one: an attack ends the turn

</details>

<details>
<summary><code>during_your_next_turn</code>: nothing the map needs</summary>

- nothing the map needs: in force during a later turn, not this one: an attack ends the turn

</details>

<details>
<summary><code>from_1_pokemon</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>more_damage_this_turn</code>: nothing the map needs</summary>

- nothing the map needs: damage: no piece is about damage

</details>

<details>
<summary><code>move_damage_counters</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>on_attacking_pokemon</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>on_opponents_active</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>on_opponents_benched_in_any_way</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>on_that_pokemon</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>on_the_defending_pokemon</code>: nothing the map needs</summary>

- nothing the map needs: in force during a later turn, not this one: an attack ends the turn

</details>

<details>
<summary><code>opponent_cant_play_items_next_turn</code>: nothing the map needs</summary>

- nothing the map needs: only the opponent's cards: no piece is about the opponent's side

</details>

<details>
<summary><code>opponents_active_is_now</code>: nothing the map needs</summary>

- `Asleep`, `Confused`, `Paralyzed`, `Poisoned`, `Burned`: nothing the map needs: only the opponent's cards: no piece is about the opponent's side

</details>

<details>
<summary><code>pokemon_in_play</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>self_damage</code>: not read yet</summary>

- **not read yet** (named for the decklist): a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards to a discard pile, rules of the game the map doesn't read yet

</details>

<details>
<summary><code>this_pokemon_cant_attack_next_turn</code>: nothing the map needs</summary>

- nothing the map needs: a "can't" in force during the player's next turn, not this one

</details>

<details>
<summary><code>this_pokemon_cant_use_next_turn</code>: nothing the map needs</summary>

- nothing the map needs: a "can't" in force during the player's next turn, not this one

</details>

<details>
<summary><code>your_active_is_now</code>: nothing the map needs</summary>

- `Asleep`, `Paralyzed`: nothing the map needs: what it stops or lifts is another card's effect on a play: the engine's, and a refused play drops the line (pillar 3)
- `Confused`, `Poisoned`, `Burned`: nothing the map needs: damage between turns, or a coin flip to attack: no piece is about either

</details>

</details>

<details>
<summary><b>Continuous effects</b> (39 words: 0 with a hole, 21 read, 18 nothing the map needs)</summary>

Modifiers and restrictions of a card in play, or of a play "during this turn".

<details>
<summary><code>and</code>: read</summary>

- read as a change to a piece the engine judges: what an attached Energy pays, counted by the engine toward the Retreat Cost paid

</details>

<details>
<summary><code>attack_cost</code>: nothing the map needs</summary>

- nothing the map needs: an attack's cost: no piece is about attacks

</details>

<details>
<summary><code>attack_damage</code>: nothing the map needs</summary>

- nothing the map needs: the Prize cards a Knock Out gives: no piece is about them

</details>

<details>
<summary><code>attack_twice</code>: nothing the map needs</summary>

- nothing the map needs: an attack's damage or use: no piece is about attacks

</details>

<details>
<summary><code>cant_play_ace_spec</code>: nothing the map needs</summary>

- nothing the map needs: what it stops or lifts is another card's effect on a play: the engine's, and a refused play drops the line (pillar 3)

</details>

<details>
<summary><code>damage_done</code>: nothing the map needs</summary>

- nothing the map needs: damage or HP: no piece is about either

</details>

<details>
<summary><code>damage_taken</code>: nothing the map needs</summary>

- nothing the map needs: damage or HP: no piece is about either

</details>

<details>
<summary><code>each_pokemon_in_play</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>has_a_tool_attached</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>has_energy_attached</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>holder</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>hp</code>: nothing the map needs</summary>

- nothing the map needs: damage or HP: no piece is about either

</details>

<details>
<summary><code>if_knocked_out_by</code>: nothing the map needs</summary>

- nothing the map needs: the Prize cards a Knock Out gives: no piece is about them

</details>

<details>
<summary><code>in_the_active_spot</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>less</code>: read</summary>

- read as a change to a piece the engine judges: a word of the Retreat Cost paid row: the engine judges it on a copy with the card put into play (`Piece::changed_by`)

</details>

<details>
<summary><code>more</code>: read</summary>

- read as a change to a piece the engine judges: a word of the Retreat Cost paid row: the engine judges it on a copy with the card put into play (`Piece::changed_by`)

</details>

<details>
<summary><code>no_abilities</code>: read</summary>

- read as a change to a piece the engine judges: a word of the Retreat Cost paid row (it can turn off an Ability's change to the cost), judged by the engine on a copy; what else it stops is the engine's (pillar 3)

</details>

<details>
<summary><code>no_abilities_except</code>: read</summary>

- read as a change to a piece the engine judges: a word of the Retreat Cost paid row (it can turn off an Ability's change to the cost), judged by the engine on a copy; what else it stops is the engine's (pillar 3)

</details>

<details>
<summary><code>no_knock_out_itself_abilities</code>: nothing the map needs</summary>

- nothing the map needs: what it stops or lifts is another card's effect on a play: the engine's, and a refused play drops the line (pillar 3)

</details>

<details>
<summary><code>no_special_conditions</code>: nothing the map needs</summary>

- nothing the map needs: what it stops or lifts is another card's effect on a play: the engine's, and a refused play drops the line (pillar 3)

</details>

<details>
<summary><code>of_attack</code>: nothing the map needs</summary>

- nothing the map needs: its attack's own cost: no piece is about attacks

</details>

<details>
<summary><code>opponents_active</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>prevent_all_damage_from_attacks</code>: nothing the map needs</summary>

- nothing the map needs: an attack's damage or use: no piece is about attacks

</details>

<details>
<summary><code>prevent_damage_from_attacks</code>: nothing the map needs</summary>

- nothing the map needs: an attack's damage or use: no piece is about attacks

</details>

<details>
<summary><code>prevent_effects_of_attacks</code>: nothing the map needs</summary>

- nothing the map needs: an attack's damage or use: no piece is about attacks

</details>

<details>
<summary><code>prize_cards</code>: nothing the map needs</summary>

- nothing the map needs: the Prize cards a Knock Out gives: no piece is about them

</details>

<details>
<summary><code>provides</code>: read</summary>

- read as a change to a piece the engine judges: what an attached Energy pays, counted by the engine toward the Retreat Cost paid

</details>

<details>
<summary><code>resistance</code>: nothing the map needs</summary>

- nothing the map needs: damage: no piece is about damage

</details>

<details>
<summary><code>retreat_cost</code>: read</summary>

- read as a change to a piece the engine judges: a word of the Retreat Cost paid row: the engine judges it on a copy with the card put into play (`Piece::changed_by`)

</details>

<details>
<summary><code>set</code>: read</summary>

- read as a change to a piece the engine judges: a word of the Retreat Cost paid row: the engine judges it on a copy with the card put into play (`Piece::changed_by`)

</details>

<details>
<summary><code>that</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>that_is</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>to</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>used_by</code>: nothing the map needs</summary>

- nothing the map needs: the Prize cards a Knock Out gives: no piece is about them

</details>

<details>
<summary><code>weakness</code>: nothing the map needs</summary>

- nothing the map needs: damage: no piece is about damage

</details>

<details>
<summary><code>when_holder</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>while_holder</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>your_opponent</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

<details>
<summary><code>your_pokemon</code>: read</summary>

- read as a change to a piece the engine judges: applied by the engine on a copy, for a word of a piece it judges

</details>

</details>

<details>
<summary><b>Zones</b> (13 zones of the engine)</summary>

Every zone the engine has for a card: a place of the map, not a place yet, or no place a piece is about.

- `Hand`: a place of the map: the hand
- `Deck`: a place of the map: the deck, as the player knows it
- `DeckTop`: **not a place yet** (named by the word that moves cards there): a known top or bottom of the deck: the map reads the deck as one pool
- `DeckBottom`: **not a place yet** (named by the word that moves cards there): a known top or bottom of the deck: the map reads the deck as one pool
- `Active`: a place of the map: the Active Spot, a Pokémon by its top card
- `Bench`: a place of the map: the Bench, a Pokémon by its top card
- `Discard`: a place of the map: the discard pile
- `Prizes`: **not a place yet** (named by the word that moves cards there): the Prize cards: an unknown one is read as in the deck until the player looks at it (`Piece::InDeck`), a known one has no piece
- `LostZone`: **not a place yet** (named by the word that moves cards there): the Lost Zone
- `Stadium`: a place of the map: the Stadium in play
- `Pending`: no place a piece is about: a card being played or looked at: between places for one play
- `Stack`: **not a place yet** (named by the word that moves cards there): under an evolved Pokémon: the cards it evolved from
- `Attached`: a place of the map: attached to the Active, or to a Benched Pokémon

</details>

<details>
<summary><b>Rules of the game that move cards without a play</b> (6 rules)</summary>

- KnockOut: **not read yet** (named by the word it is in): the Pokémon and its cards to its owner's discard pile: named by the word whose damage brings it (`damage_counters`, `self_damage`, `damage_for_each`)
- PrizesTaken: **not read yet** (named by the word it is in): Prize cards into the hand, a place the map has no piece for yet: named by the word whose damage brings the Knock Out
- Promotion: read as a move: a Benched Pokémon to the Active Spot, with a move of the player's Active out of play (an Ability's own Pokémon)
- TurnDraw: nothing the map needs: before any play of the turn: the position the map starts from holds it
- Setup: nothing the map needs: before the first turn
- Checkup: nothing the map needs: between turns, after the turn the map is about

</details>
