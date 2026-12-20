import { useState } from 'react'
import useCardImage, { highResImage } from '../components/useCardImage.ts'
import type { CardDb } from '../cards/db.ts'
import type { Card } from '../cards/types.ts'
import { printLabel } from '../cards/ids.ts'
import monogram from '../assets/monogram.svg?raw'
import { questionName } from './questionPrint.ts'
import './cardBack.css'

/**
 * A card on the board: its small image from the card data's CDN (never hosted here), a drawn
 * face when there's no image, or our own card back for cards the viewer doesn't know. The
 * size comes from the parent; labels go on the button around it, so the image has no alt.
 * `large` (a close-up) also loads the CDN's high-res image over the small one.
 */
export default function CardFace(props: {
  db: CardDb
  print: string | null
  back?: boolean
  alt?: string
  large?: boolean
}) {
  // Keyed by print, so failed images don't stick to the next card shown here.
  return <Face key={props.print ?? ''} {...props} />
}

function Face({
  db,
  print,
  back = false,
  alt = '',
  large = false,
}: {
  db: CardDb
  print: string | null
  back?: boolean
  alt?: string
  large?: boolean
}) {
  const card = print === null ? undefined : db.cardOfPrint(print)
  const image = useCardImage(card)
  if (back || print === null) return <CardBack />
  const inQuestion = questionName(print)
  if (inQuestion !== null) return <QuestionFace name={inQuestion} />
  if (image.src) {
    const high = large ? highResImage(image.src) : undefined
    if (high) {
      return (
        <span className="rc rc-large">
          <img
            key={image.src}
            src={image.src}
            alt={alt}
            decoding="async"
            draggable={false}
            onError={image.onError}
          />
          <HighRes key={high} src={high} />
        </span>
      )
    }
    return (
      <img
        // Keyed by URL, so the backup gets a fresh img rather than the failed one's state.
        key={image.src}
        className="rc"
        src={image.src}
        alt={alt}
        decoding="async"
        draggable={false}
        onError={image.onError}
      />
    )
  }
  return <BlankFace card={card} print={print} />
}

/**
 * The high-res image laid over the small one, shown once it has loaded, so the small image
 * (usually cached from the board) shows at once and the sharper one never flashes blank.
 * If it fails, the small one simply stays.
 */
function HighRes({ src }: { src: string }) {
  const [loaded, setLoaded] = useState(false)
  return (
    <img
      className={loaded ? 'rc-high loaded' : 'rc-high'}
      src={src}
      alt=""
      decoding="async"
      draggable={false}
      onLoad={() => setLoaded(true)}
    />
  )
}

/** A card whose print an import question asks about: its name under a question mark. */
function QuestionFace({ name }: { name: string }) {
  return (
    <span className="rc rc-blank rc-question">
      <span className="rc-mark" aria-hidden="true">
        ?
      </span>
      <span className="rc-name">{name}</span>
    </span>
  )
}

function BlankFace({ card, print }: { card: Card | undefined; print: string }) {
  return (
    <span className="rc rc-blank">
      <span className="rc-name">{card?.name ?? printLabel(print)}</span>
      {card?.kind === 'pokemon' && (
        <span className="rc-info">
          {card.hp} HP · {card.types.join(' / ')}
        </span>
      )}
      {card?.kind === 'trainer' && <span className="rc-info">{card.trainer}</span>}
      {card?.kind === 'energy' && <span className="rc-info">Energy</span>}
    </span>
  )
}

/**
 * Our own card back: the polygonal p from `assets/monogram.svg` (the owner's design on the
 * card's 63:88 canvas), inlined so its classes take the site's colours, on a field coloured
 * by the seat of the area it's in (cardBack.css).
 */
export function CardBack() {
  return (
    <span className="rc rc-back">
      <span
        className="monogram"
        aria-hidden="true"
        dangerouslySetInnerHTML={{ __html: monogram }}
      />
    </span>
  )
}
