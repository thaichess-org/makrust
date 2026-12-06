/**
 * React wrapper around the @thaichess-org/makrukground library
 */

import {
  useLayoutEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  type CSSProperties,
  type Ref,
} from 'react'
import { Makrukground } from '@thaichess-org/makrukground'
import '@thaichess-org/makrukground/assets/makrukground.base.css'
import './makrukground.brown.css'
import './makrukground.cburnett.css'
import { boardThemeVars, pieceSetVars, type BoardTheme, type PieceSet } from './pieceSets'

// TODO: export these types in @thaichess-org/makrukground
type MakrukgroundConfig = NonNullable<Parameters<typeof Makrukground>[1]>
type MakrukgroundApi = ReturnType<typeof Makrukground>
const INITIAL_FEN = 'rnsmksnr/8/pppppppp/8/8/PPPPPPPP/8/RNSKMSNR w 0 1'

type BoardProps = {
  // Library config (fen, orientation, movable, events, ...).
  // Changes are pushed to the live board via api.set(), so keep this object
  // referentially stable (useMemo / state) to avoid re-applying it on every render.
  config?: MakrukgroundConfig
  // Optional ref that receives the library Api once the board is mounted,
  // so a parent can imperatively call move(), getFen(), toggleOrientation(), etc.
  ref?: Ref<MakrukgroundApi | null>
  // Extra class for the host element (e.g. to pick a board/piece theme).
  className?: string
  // Inline styles for the host element; merged over the defaults below.
  style?: CSSProperties
  // Which folder in public/pieces/ to draw the pieces from (see pieceSets.ts).
  // Changing it just swaps CSS variables, so the board isn't recreated.
  pieceSet?: PieceSet
  // Which board background image to use (see BOARD_THEMES in pieceSets.ts).
  boardTheme?: BoardTheme
}

const defaultStyle: CSSProperties = {
  width: '100%',
  aspectRatio: '1 / 1',
}

const Board = ({
  config,
  ref,
  className,
  style,
  pieceSet = 'cambodian',
  boardTheme = 'wood1',
}: BoardProps) => {
  const hostRef = useRef<HTMLDivElement>(null)
  const apiRef = useRef<MakrukgroundApi | null>(null)
  const configRef = useRef(config)

  useLayoutEffect(() => {
    configRef.current = config
    if (config) apiRef.current?.set(config)
  }, [config])

  useLayoutEffect(() => {
    const host = hostRef.current
    if (!host) return () => {}

    // Hand our own element to the library
    // It clears the element, adds the `cg-wrap` class and renders the board into it.
    const api = Makrukground(host, configRef.current)
    apiRef.current = api

    return () => {
      api.destroy()
      apiRef.current = null
      host.innerHTML = ''
    }
  }, [])

  useImperativeHandle<MakrukgroundApi | null, MakrukgroundApi | null>(ref, () => apiRef.current, [])
  const hostStyle = useMemo<CSSProperties>(
    () => ({
      ...defaultStyle,
      ...pieceSetVars(pieceSet),
      ...boardThemeVars(boardTheme),
      ...style,
    }),
    [pieceSet, boardTheme, style],
  )

  // React only owns this empty div; everything inside it is managed by the library.
  // It must stay childless so React never tries to reconcile the library's DOM.
  return <div ref={hostRef} className={className} style={hostStyle} />
}

export { Board, INITIAL_FEN, type MakrukgroundApi }
