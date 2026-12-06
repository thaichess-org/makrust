import { useMemo, useRef } from 'react'
import './App.css'
import { Board, INITIAL_FEN, type MakrukgroundApi } from './components/Board/Board'
const boardStyle = { width: 480 }

function App() {
  const config = useMemo(() => ({ fen: INITIAL_FEN, orientation: 'white' as const }), [])
  const boardRef = useRef<MakrukgroundApi | null>(null)

  return (
    <>
      <h1>Welcome to thaichess.org!</h1>
      <div>
        <Board config={config} ref={boardRef} style={boardStyle} />
      </div>
    </>
  )
}

export default App
