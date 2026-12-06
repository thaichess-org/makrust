import { createFileRoute } from '@tanstack/react-router'
import { PasswordReset } from '../components/auth/PasswordReset/PasswordReset.tsx'

export const Route = createFileRoute('/forgot-password')({
  component: PasswordReset,
})
