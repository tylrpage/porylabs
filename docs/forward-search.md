# The forward search

The solver being built (M6d). Its rules are the pillars
([ADR 0009](adr/0009-solver-pillars.md)); why it replaces the older solvers is
[ADR 0017](adr/0017-the-forward-search.md); how a chance step's groups split is
[ADR 0012](adr/0012-draw-groups-split-on-demand.md).

**What else to read.** From `docs/solver.md` (370 KB, nearly all of it about the line rules and the map
of ways, which this replaces) only "From where, knowing what" and "Goals"; its "Reference search (tests
only)" is the exhaustive search the tests compare with. Don't read the rest for this work, and don't
bring its designs over: no line is built, ordered or given odds outside the search.

`forward.rs`, `relevance.rs`, `bound.rs` and `unread.rs`; this turn's goals only so far. Decided on 2026-12-21 to replace the
line rules and the map of ways ([ADR 0017](adr/0017-the-forward-search.md)); the site runs the line rules
until the owner approves the switch.

**Two parts.** **Relevance** walks a graph back from the goal and answers one question: can
this card, or this play, matter to the goal for the rest of this turn? The **forward search**
then tries every relevant play the engine allows, in any order, and averages over every draw.
No rule proposes a line, so there is no line rule to miss one.

**Relevance.** The goal's cards are wanted. A play that can bring something wanted helps, and
what it needs (the Pokémon with the Ability, "if you have Solrock in play", the Energy a cost
discards, a Pokémon a switch can bring in, room for a Tool) is wanted in turn, until nothing more
joins. A condition that already holds wants nothing, unless a play may end it: the Pokémon it holds by
leaves play, evolves or is devolved into one it doesn't hold by, or has to be on the Bench and may become
Active (who is Active matters, or a play may bring it in) with no other such Pokémon in play that stays so.
A Stadium in play is wanted again too when an effect may take it away. Then the draws
before that play have to tell another such card apart. It errs towards relevant: a card wrongly relevant costs time, one wrongly ignored makes the
odds too low, never too high.

**What an effect does is described once** (`describe.rs`), from its own fields: the cards it
**moves** (which, whose, from where, to where, chosen or drawn, how many), what it **changes** that
the engine judges a play by (a Retreat Cost, an attack's cost, Abilities taken away, ACE SPECs
stopped, the Active's Special Conditions), and what its fields **need** (a condition, the hand's
size, the Bench's). There is no catch-all: a new word, or a new field of one, doesn't compile until
it is described. Relevance matches on no effect word, only on these moves, changes and needs; the
map of ways' moves come from here too.

**The list of how every word is read** is `solver/src/solver/words.md`, for the owner: a row for each
value of each public word's fields, written from the descriptions by a test
(`solver/src/solver/tests/words.rs`), the ones not known first. The test fails when the list is stale or a
public word has no row. That relevance and the search name no card and no word is a test too
(`solver/tests/names_no_card.rs`): they may look a card file up, only to have it described.

**What a play needs is described once too**, in the same file and one form (`Play`): where its card
is used from, what fires it (a move of the card), its limits, what must hold, and its costs and
steps. The game's own actions are plays in that form (`GAME`): Benching, evolving, the turn's
attachment, a Tool, a Stadium, the retreat. A lasting effect (`Lasting`) has where its card has to be, what it changes and
what must hold; an attack's own cost text is one. Every field of a card file is named there, so a new condition, limit, trigger or
field doesn't compile until it is described. Relevance names none of them. How each is read:

- **What must hold** (a Pokémon or a Stadium of a name, the Active, an Energy or a Tool attached,
  room, a Pokémon the effect or trigger can apply to) is wanted. What an earlier turn decided is asked of the engine, and a play that fails it is
  out. The Prize cards left change only by a Knock Out (below). What an earlier step of the play must have
  done is a move of the play, and its cards are wanted.
- **The cards a play moves** are wanted where it takes them from: a cost's cards in the hand, a Pokémon
  that passes on the Bench for a switch. While a play that helps has a cost of any
  cards, every play that leaves more cards in the hand than it takes helps too: the hand may have
  enough cards but none to spare. An Ability that runs when its card is played from the hand takes that card
  as well (Meowth ex's search leaves no more than before), unless the card is wanted in play anyway.
- **A card taken just to pay with** (#317). While anything still to come this turn can take cards of any kind from
  the hand (a play that helps, or a step left of the play being made, if that play helps), every choice that takes cards into the
  hand may take cards that don't matter, as many as its text allows beside the wanted ones: a search or a look,
  from the deck or the discard pile, of a play still to be made or of the one being made. Why the play was made isn't asked
  (Poké Pad played only to shuffle takes a Pokémon for Secret Box's cost). Whether a play is tried is the rule above. So
  the cards that don't matter are told apart by which of those choices find them (`Relevant::pays`, `roomy`). A step
  left that takes cards of a kind wants those cards (`Turn::spending`), as it does for a play still to be made. A play
  that doesn't help, an Ability tried because its Pokémon matters, brings nothing by being paid for. Whether the search tries a
  play is asked in one place (`Used::is_tried`). No Standard card takes a card into the hand and then has a cost, so
  two test-only cards show it (`solver/src/solver/tests/paying.rs`).
- **Limits** are the engine's queries (`Limit::reached`). A limit on each Pokémon is a new one for a
  Pokémon that comes into play.

**What can still happen this turn** is worked out from the same descriptions, forward from the board: every
play whose limits aren't reached and whose needs could hold puts its cards into play, over and over until
nothing more joins. Whether a Pokémon may evolve is the engine's answer, for each in play now and for one put into play,
evolved or devolved this turn: free to, never, or only with an effect that lifts what bars it, and how
much that effect has to lift (`Session::lift_to_evolve`, `lift_to_evolve_once_played`, `_once_evolved`,
`_once_devolved`). An effect that lets Pokémon evolve early (Forest of Vitality, Eevee's Ability)
counts for a Pokémon and the card onto it when it is in play or can still get there, its description takes
both, it lifts enough, and its condition could hold; then playing it, and what makes its condition hold
(the Pokémon it names, a switch, a new opponent's Active), helps. Relevance only proposes: the
engine checks each `Evolve` on its own board. A card put on a Pokémon, by the game's own evolving or by an
effect (Salvatore), wants every Pokémon that may still come into play and take it, though
one that may is in play: that one may evolve first. While
such an effect is being resolved its moves still count, though its card's limit is reached.
A goal's Pokémon that can't get into play this way is a final 0%. A card attached in play isn't gone while something takes cards from the
discard pile, since the retreat discards Energy (`Returns::attached`; the line rules' ceiling and the
exhaustive search read it too). For Energy a Pokémon is short of, one attached to another isn't gone
either while an effect moves cards between Pokémon (`Returns::between`).

- **A total of Energy** (an Energy attached part that names no Pokémon) makes where Energy is matter at once,
  since any Pokémon may have it. A Pokémon is wanted in play for it when an Energy
  that is attached, or may still be this turn, counts for more on it than on another of their Pokémon in play or to come (`energy_counted`, the goal's own count, by what the
  engine says the card provides there): Neo Upper Energy on a Stage 2, Prism Energy on a Basic. So it is
  evolved into, devolved to or Benched for that alone. Each part of a goal is read this way on its own: one
  whose Pokémon can't come into play adds nothing.
- A move **helps** when it brings a wanted card to the hand or into play, changes who is Active or
  where Energy is when that matters, takes something in the way out of play, or makes room.
- Playing a Stadium helps when the goal names it in play.
- A switch wants the Pokémon its text asks for. One that takes any wants any only while the Bench
  may run out: fewer than two of the player's Pokémon in play stay there whatever is still played (none may
  leave play or be Knocked Out, as it is or as what it may evolve or be devolved into).
- A play that moves an Energy from one Pokémon to another (`attach` from `AnotherPokemon`) wants a Pokémon
  in play that may get it, and two Pokémon in play, whatever they are: the other holds it. It adds no Energy: only an Energy that comes from
  outside play makes the cards it takes wanted.
- An effect that puts Energy only on Benched Pokémon (Eelektrik's Ability) makes who is Active matter, when which
  Pokémon has the Energy does and a wanted Pokémon is the Active or may be brought in: a Switch puts it on the
  Bench first. One that puts it only on the Active always does.
- A play that attaches cards it finds in the deck (`attach` from `Deck`) is up to two moves: from the deck to
  the hand, as many as its text keeps, and from the deck onto a Pokémon, the others. Every card that passes
  counts as wanted for the second while Energy matters, whatever its type: with only one found, that one
  goes to the hand, so a type no goal needs may be what lets the other be attached.
- While a play is being resolved, the cards a step of it still to come may attach from outside play count as
  wanted as they did before it was made (`Turn::attaching`, from the engine's steps ahead): its own limits are
  reached by then, one Supporter a turn among them, so it isn't a play that can still be made. Without this, a
  Supporter drawn after the turn's attachment found no Energy (2026-12-23).
- A play that attaches one card to each of several Pokémon wants more Pokémon that pass in play, while fewer
  than the cards it may attach pass and stay (one more than that on the Bench, while one of them may become
  Active). A Pokémon in play is known by its name, so it counts as passing only when every card of that name
  passes (one Miraidon ex is a Future Pokémon, another isn't).
- A play that takes a whole Pokémon out of play, not one from the Bench, wants another Pokémon in play
  while the Bench may run out in that sense: with none left the game is lost.
- Play is a place a card can wait in, as the deck and the discard pile are: a move that puts a wanted card
  into play matters when another that helps takes cards on from there (Wondrous Patch, then Scoop Up
  Cyclone, for the Energy in the hand).
- **A loop of plays ends**: a position met again on its own line brings nothing new (`docs/solver.md`,
  "A loop of plays ends"). With a coin, a draw or the opponent's choice in the loop it might, so the
  answer is then only "at least".
- **What a draw counts as alike holds for the rest of the turn.** So a condition read off this board has to
  cover every board the plays still possible can lead to: once it says a card doesn't matter, no play may
  make it matter. The Bench above counts the Pokémon that stay, not the copies the player has; a copy in
  play whose Ability is limited for all copies together makes another worthless only while no play may end
  that it is there, and no effect may take its Ability away as the Active; a Pokémon that takes itself out of
  play may be made the Active first; and an Energy attached from the hand can be taken back once it is, so it
  counts before it is.
- **The player's own Pokémon may be Knocked Out** by a play that moves or places damage counters, or, with
  counters on it now, by a change of HP that starts or ends (Lively Stadium replaced) or a play that takes
  cards off it (Strange Timepiece). Each description says which of the three it is (`KnocksOut`). It then counts as one
  that may leave play, and the Active as one that any Benched Pokémon may follow.
- A card attached to a Pokémon (either player's) or a Stadium leaving play helps when it is in the way, or
  a wanted Tool has no room.
- A move into the deck, the discard pile or the prizes (the retreat's cost too) helps when other moves that help take a wanted card on
  from there, to somewhere it couldn't go from where it was. A look at the top cards that puts the others on
  the bottom or in the discard pile is such a move. The turn's attachment is used up by a card attached from the
  hand, so an Energy that an effect attaches from the discard pile is worth discarding. A cost takes cards that can't help first, for
  each choice of the cards worth discarding (`Relevant::worth_discarding`, the same rule). A shuffle moves the deck's known
  top and bottom cards in among the others, so it helps a draw or a look while there are any.
- **Cards put on top of the deck** (#319), from the deck or the hand, are a move like any other: the
  top is a place in the deck (`At::PlaceInDeck`), and a search of the deck that puts them there shuffles the rest first.
  In which order they go, and that a draw or a look then takes them with no chance, is the engine's. Such a move helps
  when a move that helps takes the card on: any that takes cards of the deck, so a card in the hand
  that can't be played from there may be evolved into or attached from the deck. Within the deck only the card's
  place changes, so only a draw or a look makes that worth it.
  Any card put on top also pushes the known ones there down, so while a place in the deck is known, or may be before the turn
  ends, putting one there helps a draw or a look that helps, whichever card it is. "Can't be played from there" is asked of each Pokémon
  the card may go on: a Riolu Benched this turn may need Lucario from the deck while an older one takes it from the hand.
- **An Ability used from the hand** (#320, Talonflame ex) is a play of the card where it is used from: the card
  has to be in the hand, however it gets there, and each copy has its own use, once a turn while it stays there
  (`used_from_the_hand_this_turn`, the engine's). Using it leaves the card in the hand unless
  a step moves it, unlike a Trainer card, so what it draws or finds is all gain for a cost to pay (`Play::spends_its_card`).
  A step that moves the card whose text it is from outside play (`How::This` from the hand) brings that card alone, and
  no other card that is like it. A card put into play from another zone is asked whether it could be put there from the hand
  by a play that nothing but room can stop (`put_there_from_the_hand`): one whose own way has a condition or a cost may still be worth
  putting on top of the deck for a play that Benches it from there.
- **A choice is read option by option** (#321, `Play::steps`): each option of "Choose 1", and the step of "You may …. If you
  do, …" with what follows from it, is read apart from the steps that always run. Taking none is one more option where the card
  allows it, and then nothing of the step runs. What an option needs or gives up is a need of that option alone, wanted only when the
  option, or one offered inside it, brings something: a card that only one option discards isn't wanted for the others. A
  cost paid as part of the play (`Play::ways` has each way through the choices, "discard 2 cards" in one mode) is that option's too. Room beside wanted cards is counted for each way through, not all
  of them together. One case goes further: where the player **can't** decline, what they have decides which options the engine
  offers, so the needs of the options that bring nothing are wanted too while a way through the play that has one does bring something (two
  hands alike but for a card such an option takes aren't alike). While a play is being made, what the player can't leave runs whatever
  the play still brings, so the cards of a kind it takes stay wanted to its end, on the last draw too (`Play::cant_be_left`). The play
  being made may be one that something else set off, an attachment say (`Session::text_set_off`). The search tries every option the engine offers, and none where it
  may be left. The boards are in `choices.rs`, on test-only texts: no Standard card has such a step before the attack that
  the engine can run, or an option that costs cards of the hand.
- **Back to where it was**: a card that leaves the hand and comes back is worth moving when a play that helps takes every
  card of the hand that is like it (`How::All`: Carmine's discard, a hand shuffled into the deck). Put on top of the deck,
  or discarded for a play that takes it back, it isn't lost with the others.
- **The use of the Stadium in play**, while it is being resolved, is asked whether it helps as a Trainer or an Ability is
  (`Session::stadium_in_use`): the search always tries it, and what one that doesn't help takes from the hand is no cost to pay for.
- **A look at the top cards** is a chance and then a choice (`How::Found`): like a draw it is only worth it
  while the search may go through one, and like a search it brings only cards that pass. From the chance
  to the choice its cards count as coming, whether or not another draw may follow. A card it saw and
  that doesn't matter is alike with the others of its kind, as in the hand. Cards put on the bottom
  together have no order, so two positions that differ only by it are one (`key.rs`). A look may attach what
  it takes: where a card may go is then described once for it and for `attach` (`describe.rs`, `given`), and
  nothing else in relevance or the search is about it.
- **While the player doesn't know which cards are prizes, a play that shows cards of the deck helps** (a
  search or a look, whatever it may take): which play comes next may depend on what it shows, as which
  of two Supporters finds its card. It is so while they have prizes left and haven't seen their whole
  deck (`has_seen_deck`), something is wanted, and the search may still go through a chance.
- A change helps when what it changes is wanted, or when an Ability it takes away is in the way.
- While who is Active matters, the retreat is still to be made and another play may bring a
  Benched Pokémon in (a switch that takes it, or the Active leaving play), an Energy attached to it on
  the Bench may matter: it pays the Retreat Cost there, and may not be in the hand any more by then.
- When the opponent takes the Active's Abilities away, who is Active matters if the Active, or a Pokémon a
  play other than the retreat may bring in, is wanted in play or may evolve into a Pokémon that is.
- **Evolving the Active so that it can retreat** (#323). When who is Active matters, a card that can go on top of the
  Active is wanted in play if the Active could then retreat when it can't now, or for less. The engine says so
  for the board as it is, wherever the card is (`Session::evolving_helps_retreat`; `docs/engine.md`, "What evolving does for a
  retreat"): it evolves the Active on a copy and asks both boards the same. So relevance has no list of what stops
  a retreat or of what evolving ends: Asleep, "can't retreat", a cost made dearer. Being Confused stops no retreat, so it
  doesn't count.
  What isn't on the board yet is read from the cards, for any Pokémon that may evolve and be the Active by then: the
  new card's printed Retreat Cost is less, an Energy that may be attached provides more on it (`units_on`: Neo Upper Energy
  pays 2 once Duosion is Reuniclus), or an effect tells the two apart. That one makes the cost less for what passes and
  only the new card does, or more and only the old one does (Magnetic Metal Energy on Onix, which evolves into Steelix).
- **A gap:** an effect an attack left on the Active that takes its Ability away ("during your opponent's next turn, the Defending
  Pokémon has no Abilities") also ends when it evolves, is devolved or goes to the Bench. Relevance doesn't want any of those
  for that, so the odds may be too low. No attack of a Standard card says so (2026-12-24).
- **Another gap**, older than #323: a play of the player's own that puts a Special Condition on their Active, which evolving
  would then end. The engine is asked of the board as it is, so until that play is made the card that evolves the Active may count as
  not mattering, and the odds may be too low. No Trainer or Ability in Standard puts Asleep or Paralyzed on the player's own
  Active (2026-12-24).

**Not known.** A value nobody has read, or that the engine can't run, says what is missing. The
part of a card that uses it (an Ability, an attack, a Trainer's or Energy's text) isn't supported:
relevance leaves it out, the rest of the card counts, and the answer names it
(`Odds::not_supported`; `this_turn` is false for an attack or a trigger of the opponent's turn, which
no goal of this turn could see). When such a part runs by itself on another play (an attach
trigger), or a Stadium in play does, no two cards are counted as alike. A card with text and no card
file is named the same way, part by part. So is a part that asks what the record doesn't state
(`Session::unstated`, `docs/adding-plays.md`, "Set-up boards"). A part that asks which Supporter was played this turn is
left out in any record: the search doesn't yet weigh playing one Supporter for what it lets another card do. A 0% with a part of this turn named is "not known", never "can't".

**A card nobody has read is never played** (`unread.rs`, `Relevance::is_read`). Before any reason to make a play, the
search asks whether what it does is read:

- A **blank card** (`Card::blank`, on a set-up board with no decklist) has no text, so there is nothing to read: it is never named, and no
  play uses it.
- An Item, a Supporter, a Stadium, a Tool or a Special Energy with **no card file** is never played or attached, from the
  hand or by an effect of another card, even when the goal or a condition names it or the hand's size matters. The
  engine plays one as blank, with no cost and no condition of its own (Ange Floette without a Prism Tower), so a line with
  one may be a line the player can't make. It may still leave the hand by a play that is read, such as a cost that discards it. What
  is in play when the question is asked stays there.
- With a card file, a text that isn't supported isn't used: the Item or Supporter isn't played, the Ability or the Stadium
  isn't used. The rest counts: a Stadium, a Tool or an Energy with a file still gets into play, and an Energy pays
  what it provides. The engine plays such a text as the file says, so the odds may be lower than the exhaustive search's there.
- A Pokémon is Benched and evolved whether or not it has a card file: its text is its Ability and its attacks. An
  Ability nobody has read is only named: the engine runs the game without it, so one that forbids something (Slaking ex,
  which can't attack while the opponent has no Pokémon ex or V) isn't held to. The same goes for the opponent's cards in play, and for a Stadium in play. The odds can be too high
  there: Iron Thorns ex on the opponent's side takes no Ability away until it has a card file. That is accepted
  (owner, 2026-12-23), as the player is told the card is unsupported.

**Known but for a Knock Out.** Damage counters placed or moved, a change of HP (as it starts or
ends) and devolving may Knock Out a Pokémon, and Prize cards are taken for it. That isn't read as a gain:
it is named the same way, but the rest of the part still counts. A Stadium
that acts when a Pokémon is put onto a Bench is named too: what it does isn't read as a gain.

**A line stops where the player takes a Prize card** (`Search::took_a_prize`), until #285 reads a Knock Out with
everything it does and removes this rule (a special case, the owner's OK of 2026-12-22). Once the engine has
written that the player took a Prize card (`takePrizes`) since the question's position, no more plays are made and
the goal is checked, after the play that brought the Knock Out has fully resolved. The card taken goes to the
hand unseen and doesn't count (`docs/solver.md`, "From where, knowing what"). One the opponent takes, for the
player's own Pokémon, ends no line, nor does one taken earlier in the turn than the question. So a Knock Out
brings no Prize card within reach: the bound and the question of which cards in the prizes are alike count the
prizes as on any other board, from one list (`Relevant::out_of_prizes`). The answer names the plays that ended a
line this way short of the goal (`Odds::ended_by_prizes`). Their last Prize card ends the game before the goal
is checked, so the goal isn't reached, as in any game that ends first; that play is named too. The exhaustive search the tests compare with stops
there too, so what checks the rule itself is the boards worked by hand in `solver/src/solver/tests/knock_outs.rs`,
each also asked of the exhaustive search that goes on. Before and after (2026-12-23), no odds changed on 833 real
questions (at most 60,000 positions each) or on the 608,241 of the small boards of one card and of two, and no
question took fewer positions: none of them has every copy of a wanted card prized with such a play to make.

**Merging.** Every other card is **ignored**, and a draw counts ignored cards by **kind**:
cards of a kind are alike for the rest of the turn. A play that makes more than one search
(Hilda) may have room for ignored cards beside a wanted one, and any choice may take one to pay with (above), so
the kinds are split by which of those searches find them, and only those take ignored cards. In the deck and the prizes
more is alike: with no draw left that can help, a card there matters only if a search still
finds it, so which Items are prized no longer splits anything. The search checks the claim
itself: `Work::told_apart` lists cards a draw took as alike that a later position told
apart. It must be empty.

Before the player's first look at their deck, a card they saw go into it is no prize, and one they didn't may be. So
ignored cards aren't alike where one's chance to be a prize is its own (`PrizeWeights`): drawn, each says something else of
what is left in the deck. Until 2026-12-24 they were counted together there, and odds came out too low (0.338, not 12/35, on a board
worked by hand in `draw_groups.rs`), or could have come out too high. The keys of what the search keeps, of a position and of a draw,
still counted them together until #321 (`evenly_prized`; 0.14245, not 1/7, there too).

**Accepted** (owner, 2026-12-24, #288): before that first look, two ignored cards not yet seen going into the deck count as alike even when one
is the only unseen copy and the other has more. Put back and drawn again, the only copy is known to be the same card, which says a little
more about the prizes, so in theory the odds could be slightly too high. No board shows it. The general rule would be that two hands are alike
only when swapping their cards can't change what the player could learn about the prizes. Always telling these cards apart changed none of 34
answers compared and made the search far slower, so it isn't done.

**The bound** (`bound.rs`) is the most a position can still be worth: the chance that as many of the goal's
cards as it counts aren't stuck in the prizes, weighed as the engine's own chance for the prizes is. It ends a
position before any play is tried when it can't beat what another play is worth (0% when every copy is
prized), and once a play reaches it. It reads no card: a copy in the prizes counts as stuck unless relevance
says a play that can still be made may take it from there (`Relevant::out_of_prizes`: a described move from
`At::Prizes` by a play still to be made or the one being made, or something not read that may run). A Prize card
taken for a Knock Out isn't one: the line stops there (above). No word takes a Prize card
yet; one that does says so in its description, and the bound follows. A total of Energy isn't counted, so the bound says nothing of it. The odds are the same with it off:
every small board of the word and pair checks is searched both ways, and real nodes are
(`solver/src/solver/tests/bound.rs`). Measured on 2026-12-22: the attack costs, the Energy and the discard pile
that the line rules' ceiling (`ceiling.rs`) also reads ended no more positions, nor did its check of whether a
card can still come to the hand (`reach.rs`), so the search uses neither. Each use of the bound pays on a few questions: without the
first, "2 Riolu and Makuhita" at Lucario 26 took 152,000 positions, not 68,000 (2026-12-22). Measured again with #317 on 464 real
questions (2026-12-23), each stopped at 10,000 positions, the search takes 2.49
million positions and 206 s with the bound, 3.65 million and 286 s without; 22 take fewer with it, 17 of them are finished only with it (15
before #317). "Riolu" at Lucario 23 takes 582 positions with it (1,306 before) and isn't finished after 200,000 without. "2 Riolu and
Makuhita" at Lucario 26 isn't finished after 200,000 either way, before or after. Without the last passes for cards to pay with (below), the
bound seemed to save nothing: the questions it saves most on weren't finished any more.

**The likeliest hands first.** A line goes through another draw only while it is likely enough to
get there. Past that it is valued by the plays that need no draw, where a card that only draws
can't matter and is ignored. Each pass lets less likely lines through, so every pass's odds are
a floor, and the pass where no draw was cut off is the answer. A search that is out of time
keeps what its last pass found and takes the earlier passes' odds for the rest, so its number is
a floor too (`tests/forward.rs` cuts real questions off partway and checks it). A draw whose groups
count a card that only draws with the ignored ones is never the end of the search: a later pass
tells it apart.

**Groups split on demand** ([ADR 0012](adr/0012-draw-groups-split-on-demand.md)). Two kinds of passes take turns
(a third comes after them, below).
A **coarse** pass starts each draw, and the look at the prizes, in few groups: by the classes the goal counts, and by
cards seen going back into a deck the player doesn't know, whose chances are their own. Every other card counts together.

- **When a line counts for the whole group**: no play on it read a card counted together (the engine's own report,
  `Session::reads`; a card gone back into the deck since, that wasn't known before the draw, counts as one), no
  choice on it takes one, and a later draw on it counts every class that has one together too. If such a card was
  seen going back into a deck the player doesn't know, a later draw's chances aren't known and the line is dropped.
- **Closing**: a group is done once a line of that kind, with no more draws, reaches the bound in it.
- **Splitting**: otherwise it splits by how many it has of one more class, while it is likely enough (`SPLIT_LEAST`,
  `SPLIT_WINS`). The classes whose cards most often closed a group come first. Past that it keeps the odds of the
  lines all its hands have, a floor. So the search splits by what has won so far, not by the card one line asked for:
  that was built and measured too (2026-12-22), and found no better odds on the five questions below
  ([ADR 0012](adr/0012-draw-groups-split-on-demand.md), "In the forward search").
- **The other passes** tell every class apart at once, as the finest groups need fewer positions to finish: with coarse
  passes alone "2 Riolu and Makuhita" at Lucario 26 took 236,000 positions, not 68,000. A coarse pass gives way
  once the coarse ones have taken as many positions as the others (up to 25,000), then one for each 10 of theirs
  (`COARSE_FIRST`, `COARSE_SHARE`). Either kind uses what the other finished.

**Cards to pay with come last** (#317). Telling the cards that don't matter apart by every search that could take one
to pay with makes many more groups: the look at the prizes at Lucario 23 ("Riolu") has 6,514. So the coarse passes
and the others take none just for that (`Relevant::more_to_pay`), and what they find is a floor. Where it reaches the bound it is the
answer. Where nothing else is left out, the last passes (`Passes::ToPay`) take them, starting at the reach
the others ended with. A search out of time before then has the odds it would have without the rule. The finished odds are the
same with every pass taking them (`With::always_to_pay`), on every small board. On 464 real questions
(`what_the_bound_saves_on_real_nodes`, 2026-12-23) it takes 2.49 million positions and 206 s so, 2.90 million and 220 s with every pass
taking them.

The finished odds are the same without coarse passes: every small board of the word and pair checks is searched both
ways (2026-12-22: 184,529 questions, none different), and a board where two hands of one group leave different decks
for a later draw is worked by hand (`solver/src/solver/tests/draw_groups.rs`).

**What is kept of a position or a draw** holds only as far as it was worked out:

- A play that read a card the group counts together has no odds in that group, checked before its draw is looked up: the
  same draw may be known from a play that read none (62.3%, not 61.1%, on a board worked by hand).
- "At most this, with this reach left" may end a position early, but it is done at any reach only when every play was
  tried or the bound is reached. Until 2026-12-22 it was kept as done, in both kinds of pass, and a few small boards
  finished too low, by up to 0.001 points.
- A draw left early, once it can't beat what it has to, is worth at most that, whatever the rounding.
- The bound counts what may come out of the prizes with every draw still to come, also where none is left.

**Left out**, all of which can only lower the odds: a play whose only gain is a thinner deck,
and what isn't known (above). Of **what a play shows** the player, relevance reads one thing: that it shows cards of the deck
while the prizes aren't known (above). Anything else a play is worth making for only because of what it shows would be left out,
until the owner decides whether to read it. No question is known to be lower for it: the 608 answers compared on the kept real
nodes and 1,944 of the small boards with unknown prizes have none.

**Checks** (`tests/forward.rs`): against the exhaustive search, wherever both finish. It too plays no card
with no card file and stops where the player takes a Prize card (`odds_with_known_cards`), or both would be too high together; it asks only whether there is a file, not
what a description says. On every
node of the wide run both finish (608, 2026-12-23) it was never above, and equal or lower only
by thinning. "X is Active" goals on real nodes have their own test. Lines where one play has to
meet another's condition or cost first are in `solver/src/solver/tests/plays.rs`.

**Every card word is checked on small boards** (`solver/src/solver/tests/every_word.rs`): each card
file's card starts in every zone it can be in, with one board for every kind of move that can bring it from
there. The boards are made from the card files, so a new card or word joins by itself. Where no other card brings it, the card also has a board
whose Active is Asleep and one whose Active can't retreat after the opponent's attack (Yveltal's Clutch); so do the pairs below. The odds are
compared with the **plain reference**: the exhaustive search with only the speed-ups that read the
engine's position (a position met before, copies of a card, plays that don't touch each other),
none that reads a description. The suite asks the questions of 66 boards, evenly spread, but for its biggest ones (`BOARDS_IN_SUITE`: a number, so that
it takes no longer as card files are added); the full run is by hand
(`cargo test --lib every_card_by -- --ignored --nocapture`) and prints where a card can't be or
isn't brought from, and why. Another run by hand
(`a_board_with_a_card_to_draw`) takes some of the boards below. Both compare the
plain reference with the search that has every speed-up off, on each question that takes that one at most 2,000
positions; it prints how many. On 2026-12-23, with #317: 5,217 boards, 63,814 questions, 57,506 of them with every speed-up off too, in
10 minutes with another run beside it; none wrong. Of the boards with a card to draw, 3,272 with 38,692 questions in 4 minutes, no odds are wrong, but on
two questions two cards are counted as alike and told apart later, **still open** (#326) and older than #317: Megaton Blower, which only
matters once a Heavy Test Stadium drawn later is in play. Relevance asks whether a Stadium is in the way (`hampers`) only of one in play, not
of one that may still get there. The odds are right there: only the player would put that Stadium down. Blowtorch (5 questions) and
Chien-Pao SSP-56 (15) do the same, before #321 too (filtered runs, 2026-12-24).

A card known to be on the top or the bottom of the deck is brought from there by every kind of move from the deck a card file
makes, a look at the top cards too: on every such board the engine has to find a line where that move brings it
(`a_known_top_or_bottom_card_is_brought…`; one board in 23 in the suite, all 2,158 by hand in 11 s). A place the boards can't set up
stops the test.

**Every part of a word is checked too** (`solver/src/solver/tests/every_part.rs`, by hand:
`cargo test --lib the_odds_fall_without_each -- --ignored --nocapture`, about 15 minutes, in two halves side by side: `SHARE=0/2` and `SHARE=1/2`). Each move, change
and need a description says, and each word whole, is left out alone (`Reader::without`), and some board's odds have to fall by more than
thinning. A need is mostly met on a board made for the card, so there are also boards where what the text needs is in the
deck and a Pokémon or a Supporter draws, and some **made by hand** (`by_hand`, all in the suite), with the odds worked out from the
card text. A word added later that no board shows gets one there, and so does a part of it shown only by the boards of three
cards or of two, which take the longest to search (owner, 2026-12-23). Where another text on the board says the same as
a part, leaving the part out alone changes nothing: Dudunsparce's draw makes it worth using whatever its shuffle
brings. Then the other is left out both times, so the odds with the part are compared with those with neither, and
the run names these apart from the parts shown.

A part no board shows is excused only by a reason worked out there:

- The rules always give it: a player always has a Pokémon in play, and a Pokémon whose own Ability it is, which passes, is there.
- No card file's effect brings it about: none puts a Pokémon onto the opponent's Bench. The test names every field of an effect
  that could say where a card goes, so a new effect or field (Accompanying Flute's, say) doesn't compile until it is looked at, and one that
  puts a Pokémon there ends the excuse.
- The engine's own odds are the same with the effect taken out of the card file, on every board of one card and of three and one
  in six of two. For a need the whole effect that asks for it is taken out: the boards have it met already, so that it always
  holds would say nothing (Boss's Orders and Luxio's condition passed that way until 2026-12-23). Only what nothing in the turn brings about,
  the Prize cards left or what was decided earlier, is taken out alone. A word that may bring a Knock Out names #285 here.
- The check of a board fails without it in another way: cards counted as alike are told apart later. Only where that board passes with the part
  read. No part is excused so any more: Blowtorch's discard from the opponent's Pokémon was, on a board that failed with it read too
  (#326), and now has a board by hand, where it takes the Tool of Genesect so that an ACE SPEC can be played.

Five needs are **listed** instead (`LISTED`, which says why for each): no board's odds fall without them. Three are of an effect in the
player's way (dearer attacks, no Abilities, no ACE SPEC cards), which relevance wants gone whether or not its need holds: it reads none of those to the
player's gain. Two are of a cure, Festival Grounds and Ancient Booster Energy Capsule, which is to the player's gain, and relevance reads
their needs. The first is that a Pokémon passes: it is the Active, and one that comes in or evolves has no Special
Condition anyway. The second is a card on it: a cure helps only when who is Active matters, and every Energy is wanted then. A test has a board for
each, where the search finds the line with the need read or not.

On 2026-12-23, of 154 words and parts, 103 are shown and 12 more with the text that says the same left out; 34 are excused
(20 by the engine's odds, 6 decided already, 7 by the rules or because nothing brings them about, 1 by a board's check, Blowtorch's, shown since #322) and 5 are listed.

A text that gives one card each to several Pokémon has another in the hand that may get one, of a name no
question asks for. A text that takes a Tool or an Energy from the opponent's Pokémon has one of each kind it may take on
their Active, so that it can be played.

**Every pair of card words is checked the same way** (`solver/src/solver/tests/every_pair.rs`): one
board for each two card files with a text of this turn, or two copies of one, and each way they can start, each where it
is used from, or wherever the other's effects take a card like it from, those first. A continuous
effect on the other side also starts as the opponent's own. An attach from
another Pokémon, and one from the deck, count as words apart from one from the discard pile. A search that finds two
cards together has both in the deck, of two types where its text asks for that.
Each copy of a card has on the board what its text needs or uses up: an Energy, a card to find, a damage counter to move. The
suite asks the questions of 66 boards; the full run is by hand
(`cargo test --lib every_pair_of -- --ignored --nocapture`, about an hour). On 2026-12-23, with #317, #318 and #310: 37,194 boards, 572,733 questions, 521,771 of them
with every speed-up off too, in 61 minutes with other work beside it; none too big, and no odds are wrong. It fails on 9 questions,
all the same on the code before #317 (6 more, Hassel with Mega Rayquaza ex or with Metang, were thinning the check didn't see until #288):
- 9 are cards **counted as alike and told apart later**, their odds right: Scoop Up Cyclone with Waitress or with Grumpig, and
  Glass Trumpet with Waitress. **Still open** (#326).

So are the boards of two copies of one card, 66 of them in the suite and all by hand (`every_two_copies`, 4 minutes: 432 boards, 5,537 questions, 4,929 of them with every speed-up off too, none wrong).

**Which pairs of words are played** is the engine's to say, and part of the suite (`every_two_words_are_both_played_on_a_board`; #322). Two words are played together only when one
line of the turn reaches both, each by a different card on the board: one Munkidori used once isn't Munkidori with itself. In tests the engine
reports each word as its text is carried out (`engine/carried_out.rs`), with the card whose text it is:
- An effect counts when it does something: a draw that draws, an attach that attaches (Janine's Poison counts only when the Energy went to the
  Active), a search that takes a card. What is behind tails, a condition that failed or a choice the player declined doesn't.
- A condition for making a play counts when the play is made; one inside the text when its step runs and it holds.
- A continuous effect counts when it applies to something, one that lasts "during this turn" too.
- A kind of effect the engine can't report on fails the test by its name. A new kind doesn't compile until someone says how it shows.

Only boards of the runs that compare the odds with the plain reference count. A pair that is on none names what stops it (`Limit`), worked out from the card files:
one is only in attacks, before which the goal is checked; both are only on Supporters; one Supporter asks that another was played; or one card has both, on an Ability
used once a turn by its name. The test fails if a card file lifts such a limit (a card that lets a second Supporter be played, say), or if a board plays the
pair after all. A pair with no limit fails, and where the search of its lines was cut off it says so: that is no reason. The same
test lists the boards left out: two that take each other's Ability away, where the engine stops.

On 2026-12-24, 1,582 pairs are played and 309 aren't: 295 with an attack's word, 10 with only Supporters, 3 that need an earlier Supporter and 1
on one once-a-turn Ability. When a word counted as soon as its card's text ran, it was 1,576 and 315. Some 30 of those 1,576, all with "if attached
to your Active", were on no board that reached them, so Janine's boards also have a Basic Active that may get the Energy. The boards also gained a
Stadium in play that the other card's own is played over, which plays 6 pairs once excused as each needing another Stadium.

**The prizes unknown** (#288): on the boards above the player has looked at their deck. The same boards are asked too as they are before
that, the 6 prizes any of the deck's cards and 6 fillers, and each question for several things also for any one of them. 12 are in the
suite, all by hand (`every_board_with_unknown_prizes`; `EVERY=7` asks one in 7). They take longer, and a question past
3,000 positions of the plain reference is left out. On 2026-12-24, `EVERY=23`: 1,944 boards, 31,005 questions, 1,186 of them too big and so not
compared, 391 lower by thinning and none wrong. It stopped only on boards with two cards whose text wasn't read, those with a step the player may leave (16 questions, read since #321). The run of them all hasn't been done.

The suite's tests of words, pairs and parts take about 10 s in all, #269's limit (2026-12-24, on 20 threads). They had grown to 16 s,
so #322 cut the boards they ask from 130 of each kind to 65 (66 since #323), and those with unknown prizes from 20 to 12.

**When to run what** (#331). The small boards' runs by hand are these; each needs `-- --ignored --nocapture`
after `cargo test --lib <name>`, from `solver/`:

| Name | What it asks |
|---|---|
| `every_card_by` | every card, by every route |
| `every_pair_of` | every pair of cards |
| `every_two_copies` | two copies of a card |
| `a_board_with_a_card_to_draw` | the boards with a card to draw, one in 8 (with a filter all of them), and those of three cards |
| `is_brought_by_every_kind` | a card known to be on the top or the bottom of the deck |
| `every_board_with_unknown_prizes` | the boards of one card and of two, the prizes unknown |
| `the_odds_fall_without_each` | every part of a word |

Each takes a **filter**, and then asks every board a change to a card or a word can move: those with that card on
them, or a card with that word anywhere in its card file (an attack's too, or inside a choice the player may
decline), the cards the board needs included. `;` stands between several, and what any of them picks is asked:
- `CARD="PRE-80;Rare Candy"`: a print, or a name.
- `WORD="Draw;Attach from Deck"`: a word by its name in the runs' output. "Attach" is only the one from the
  discard pile or the hand: the run names the other words with the name in theirs, which it leaves out.
- `BOARD="PRE-80 + ASC-105"`: several cards that are all on the board; or a board's own name.

The run of the parts picks parts instead (of the word, or of the card's words; `WORD` also takes one part's name),
and judges each on all the boards of the whole run. A part excused because no card file's effect brings it about is
always checked again. Each run says how many it picked and left out. A name that picks nothing fails, with the
closest names, or says that the run has no board of it: then that run has nothing to ask about the change. A run
that fails prints the filter that asks the failing boards alone: ask them again on earlier commits to find the
change that broke them.

A filter is enough only when every line changed is read for that card or that word alone. The widest line that fits the
change wins:

| What changed | What to run |
|---|---|
| nothing the solver or the engine reads | the suite |
| a word added, but listed as not known | the suite, until its solver half |
| a card file added or changed, its words all read already | every run but the parts, filtered to the card |
| a word that comes to be read, or whose description or effect in the engine changes | every run, the parts too, filtered to the word |
| relevance, the search, the reference, how the boards are made, an engine rule that is shared, or any doubt | the suite; the ticket says the full run is left to do |

The parts run asks whether each piece of a word's description matters, so it is only for words that are new or changed
(owner, 2026-12-23). A new card can still end the excuse of an old part: the next full run shows that.

A ticket's summary says what its tests cost (owner, 2026-12-23): each run by hand with its filter, the boards or parts picked
and the time, and the time of the suite. One that took much longer than the times below is named, with why if known.

Full runs are rare (owner, 2026-12-23): one after a few big changes, in a session the owner starts, never as part of a
queued ticket. A filtered run that would take over 15 minutes is left to that run too, and the ticket says so.
This is about the small boards only; real nodes are idea #99.

Boards picked and time, on 2026-12-23 with other runs beside each:

| Run | `CARD=PRE-80` (Dudunsparce) | `WORD=Attach` | Everything |
|---|---|---|---|
| every card | 55, 25 s | 692, 109 s | 6,178, about 10 minutes |
| every pair | 597, 101 s | 7,985, not run: 15 to 22 minutes at the rate of the runs of one card | 38,074, about an hour |
| two copies | 4, 1 s | 42, not run | 444, 4 minutes |
| a card to draw, three cards | 67, 12 s | 1,074, not run | 9,882 with a filter; without one 4 minutes |
| top or bottom | 12, 1 s | not run | 2,662, 11 s |
| prizes unknown | not run | not run | 44,696, not run: under 2 hours at the rate of `EVERY=7` (6,386 boards, 15 minutes) |
| parts | 20 parts, 7 minutes | not run | 154 parts, 17 minutes |

Since #323 there are more, each also with an Active that can't retreat: 6,781 boards of one card, 53,951 of two and 610 of two copies.
A full run of the pairs takes about 90 minutes at that rate (not run).

`WORD=Draw` picks 13,535 of the pairs, 25 to 38 minutes at that rate. So every pair of a common word is left to the full run.

**Lower only by thinning** is decided on the engine for any board (`solver/src/solver/by_thinning.rs`),
with no list of boards or games. Where the forward search named a text as not supported, the reference is worked
out again without that text too (`without_thinning_or`): odds lower by that and nothing else are listed apart, with the card. Only
the test-only Unclassified Item and Crobat's Ability may be there (`assert_right`). The reference's odds are worked
out again with the plays that only thin left out, and the forward search may not be below that.

**A play only thins** when one line without it is as likely to reach the goal, were its deck as thin (#288). That line:
- makes only plays that the line after the play makes too, by kind, card and the Basic under the Pokémon it is for, and none more
  often. Otherwise two ways to the same card would each be needless because of the other. Which answers it gives is free.
- is one line for all the outcomes of the play that its player can't tell apart. The engine plays it on the board without the play,
  so it goes by what that player sees. Which outcome it is, the unknown prizes too, only shows in how likely each of its draws is.
  So a play that shows the player something they then choose by does more than thin: on a board worked by hand, Poké Pad shows whether
  Cyrano or Colress's Tenacity still finds its card.
- never draws a card the play took out of the deck, unless the draw is of more cards than are left without them: then any of them
  may come, each as likely. When the hand goes into the deck, the cards out of it are those the play left in neither. With the prizes
  unknown, they are as likely as what the play drew or took makes them. This is all it has of the play. So where a play leaves the cards of the deck counts for the play (a look that puts cards that don't help
  on the bottom), and what the smaller deck gives doesn't (Hassel after Mega Rayquaza ex: 67/72 with the look, 8/9 without, and 76/81
  with the Energy out of the deck as often).

A pick that takes more cards than another answer is asked the same. So is a pick beside another answer that leaves as many cards out
of the deck and is worth less only for the plays that thin: with Switch to Eevee, the Energy that pays its retreat back to
Makuhita looks needed, though Switch to Makuhita does as well. Past 20,000 steps a play counts as needed, so a line
too long to follow fails a test and hides nothing.

**The speed report** (`tests/speed.rs`, by hand): which questions are over the target time, which
search more than when last kept, whose positions cost more than usual, and which plays and draws
make the positions. The target is 20 s; it is a target, not a cap. On 2026-12-23, with #317, #318 and #310 and nothing beside it, 25
of 157 questions are over it (19 before #317): 7 of the 10 hard ones, 2 of 11 for the Active, 16 of 136 of the wide run. No
finished odds changed, and a position costs 77 µs.

**Both solvers, in the browser's build** (`npm run both-solvers` from `web/`, by hand;
`web/scripts/solvers/`). It asks the forward search and the site's solver the same questions in the
WASM, each in a thread of its own, and says on which the forward search is ahead, level or behind, with the odds
and the times (`solver/target/both-solvers.md`). The questions are the speed report's, with every 4th
of the wide run's nodes, and the test lines that run. The forward search has 20 s a question, the
site's solver 60 s (it has no odds until it is done), its thinning off; `--thinning noSearches` or `all`
turns it on. Odds above the exact ones known for a question are named, as are known odds that are stale,
which are not compared with. `--quick` asks two questions.
On 2026-12-22, with thinning on, the trial's 224 questions gave 156 level, 49 ahead, 11 behind and 8 with no
answer from the site's solver. The solver as it was at the trial gives ADR 0017's 155, 50, 11 and 8 in this
tool too: the one that moved (alakazam-gengar 29, Dunsparce) is a search cut off at 20 s that gets
less far than it did then. With thinning off and the 3 test lines: 166 level, 53 ahead, 6 behind (all six cut
off at 20 s) and 2 with no answer.

With coarse passes (the same day, thinning off, before and after): 164 level, not 166; 60 ahead, not 53; 1 behind, not 6; 190 of
the 227 finish both times, with the same odds. The five questions behind for lack of time went past the site's solver:
alakazam-gengar 30, Abra 63.4% to 86.4%, Kadabra and Abra 63.4% to 85.3%, Dunsparce and Alakazam 63.4% to 79.8% (the site's
78.9%); alakazam-mlucario 70 61.4% to 80.2% (67.3%), 72 62.3% to 72.5% (71.0%). Of the 37 cut off, 20 are higher and 7
lower: six by 0.01 to 0.5 points, and alakazam-dragapult 68, Kadabra and Dudunsparce, 33.9% to 28.3%.
The questions that finish take about 30% longer (38 s to 50 s in all, at most 1.7 s more on one); the owner accepted both. Groups for each draw on those five, over all passes in 20 s, before
and after (the four-card draw, which has the most): 570 to 69, 633 to 137, 787 to 176, 82 to 18 and 187 to 21. The
full passes' own draws have as many as before.

On the final code (the same day, with #270's changes to relevance): the same 190 finish with the same odds, 164 level, 60
ahead, 1 behind. All five are still past the site's solver: 87.2%, 85.3%, 79.8%, 80.2% and 72.5%. Of the 37 cut off, 21 are higher than
before coarse passes and 8 lower: the eighth is alakazam-dragapult 41, Alakazam and Dudunsparce, 64.5% to 64.1%.

**Test lines.** `docs/test-lines.md` holds complicated lines from the owner with their exact odds,
worked out apart from the solver. The ones whose cards all have card files, or are only in play for what is
printed on them (their stage, type and Tera), are tests
(`solver/src/solver/tests/real_lines.rs`); the others wait for their cards.
