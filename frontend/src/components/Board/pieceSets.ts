/**
 * Registry of the board and piece themes users can pick from, plus helpers that
 * turn a theme name into the CSS custom properties the board stylesheets read.
 *
 *  - makrukground.cburnett.css styles each piece with `var(--piece-<color><code>)`.
 *  - makrukground.brown.css styles the board with `var(--board-bg)`.
 */
const PIECE_SETS = ['cambodian', 'ada-black', 'ada-red'] as const
type PieceSet = (typeof PIECE_SETS)[number]

const BOARD_THEMES = {
  wood1: 'wood-1.png',
  wood2: 'wood-2.jpg',
  wood3: 'wood-3.svg',
  wood4: 'wood-4.svg',
  wood5: 'wood-5.svg',
} as const
type BoardTheme = keyof typeof BOARD_THEMES

// Pawn, Bishop (khon), kNight, Rook (rua), Queen (met), Promoted Pawn, King.
const PIECE_CODES = ['P', 'B', 'N', 'R', 'Q', 'PP', 'K'] as const
const COLORS = ['w', 'b'] as const

const assetUrl = (path: string) => `url(${import.meta.env.BASE_URL}${path})`

/**
 * Builds the 14 piece variables for one set, e.g.
 * { '--piece-wP': 'url(/pieces/cambodian/wP.svg)', '--piece-bK': 'url(/pieces/cambodian/bK.svg)', etc }
 */
const pieceSetVars = (set: PieceSet): Record<string, string> => {
  const vars: Record<string, string> = {}
  for (const color of COLORS) {
    for (const code of PIECE_CODES) {
      vars[`--piece-${color}${code}`] = assetUrl(`pieces/${set}/${color}${code}.svg`)
    }
  }
  return vars
}

/** Builds the board background variable for one theme, e.g. { '--board-bg': 'url(/boards/makrukWood.png)' }. */
const boardThemeVars = (theme: BoardTheme): Record<string, string> => ({
  '--board-bg': assetUrl(`boards/${BOARD_THEMES[theme]}`),
})

export { pieceSetVars, boardThemeVars, type PieceSet, type BoardTheme }
