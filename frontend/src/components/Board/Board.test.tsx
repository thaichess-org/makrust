import { createRef } from 'react'
import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'

import { Board, INITIAL_FEN, type MakrukgroundApi } from './Board'

// Module-level configs so each render receives a stable object, as real callers should.
const initialConfig = { fen: INITIAL_FEN }
const emptyConfig = { fen: '8/8/8/8/8/8/8/8 w 0 1' }

describe('Board', () => {
  it('renders the board inside its own element, not document.body', () => {
    const { container } = render(<Board config={initialConfig} />)

    // The host div is the component's root and gets the library's wrapper class.
    const host = container.firstElementChild
    expect(host).toHaveClass('cg-wrap')
    // The library's board element lives inside the host div.
    expect(host?.querySelector('cg-board')).not.toBeNull()
    // 32 pieces in the starting position.
    expect(host?.querySelectorAll('piece:not(.ghost)')).toHaveLength(32)
  })

  it('exposes the library api through ref', () => {
    const ref = createRef<MakrukgroundApi | null>()
    render(<Board ref={ref} config={initialConfig} />)

    // getFen() returns only the board part of the FEN.
    expect(ref.current?.getFen()).toBe(INITIAL_FEN.split(' ')[0])
  })

  it('applies a new config to the existing board', () => {
    const ref = createRef<MakrukgroundApi | null>()
    const { rerender } = render(<Board ref={ref} config={initialConfig} />)

    // An empty board pushed through props should replace the pieces.
    rerender(<Board ref={ref} config={emptyConfig} />)
    expect(ref.current?.getFen()).toBe('8/8/8/8/8/8/8/8')
  })

  it('sets the piece and board theme CSS variables on the host element', () => {
    const { container, rerender } = render(<Board config={initialConfig} />)
    const host = container.firstElementChild
    // Narrow to HTMLElement so we can read its inline `style`.
    if (!(host instanceof HTMLElement)) throw new Error('expected the board host element')

    // Defaults: cambodian pieces on the wood board.
    expect(host.style.getPropertyValue('--piece-wP')).toBe('url(/pieces/cambodian/wP.svg)')
    expect(host.style.getPropertyValue('--board-bg')).toBe('url(/boards/wood-1.png)')

    // Switching sets only changes the variables; the same host element is kept.
    rerender(<Board config={initialConfig} pieceSet="ada-red" />)
    expect(container.firstElementChild).toBe(host)
    expect(host.style.getPropertyValue('--piece-bK')).toBe('url(/pieces/ada-red/bK.svg)')
  })

  it('removes the board DOM on unmount', () => {
    const { container, unmount } = render(<Board config={initialConfig} />)
    const host = container.firstElementChild

    unmount()
    expect(host?.innerHTML).toBe('')
  })
})
