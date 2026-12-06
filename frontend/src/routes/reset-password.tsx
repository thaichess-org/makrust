import { createFileRoute } from '@tanstack/react-router'
import { PasswordResetConfirm } from '../components/auth/PasswordResetConfirm/PasswordResetConfirm.tsx'

// route to `/reset-password?token=<uuid>`.
export const Route = createFileRoute('/reset-password')({
  validateSearch: (search: Record<string, unknown>): { token: string } => ({
    token: typeof search.token === 'string' ? search.token : '',
  }),
  component: PasswordResetConfirm,
})
