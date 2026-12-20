import CardName from '../components/CardName.tsx'
import type { CardRef, Part } from '../game/replay.ts'
import { useViewer } from './context.ts'
import { questionName } from './questionPrint.ts'

/** A description, with card names in their owner's colour and the card on hover. */
export function Text({ parts }: { parts: Part[] }) {
  return <>{parts.map((p, i) => (typeof p === 'string' ? p : <Ref key={i} card={p} />))}</>
}

function Ref({ card }: { card: CardRef }) {
  const { db, side } = useViewer()
  if (card.print === null) return <span className="muted">unknown card</span>
  const cls = card.owner === undefined ? undefined : `player-${side(card.owner)}`
  // A print an import question asks about: only the name, no preview.
  const inQuestion = questionName(card.print)
  if (inQuestion !== null) return <span className={cls}>{inQuestion}</span>
  const data = db.cardOfPrint(card.print)
  return <span className={cls}>{data ? <CardName card={data} /> : db.printLabel(card.print)}</span>
}

/** A player's name in their colour. */
export function Player({ player }: { player: number }) {
  const { side, name } = useViewer()
  return <span className={`player player-${side(player)}`}>{name(player)}</span>
}
