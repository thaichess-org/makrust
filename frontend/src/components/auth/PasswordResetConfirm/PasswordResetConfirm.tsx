import React, { useState } from 'react'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate, useSearch } from '@tanstack/react-router'

import type { MessageResponse } from '../../../lib/types'
import { API_URL } from '../../../lib/api'

class PasswordResetConfirmError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(`Password reset confirm failed with status ${status}`)
    this.status = status
    this.message = message
  }
}

const confirmPasswordReset = async (body: {
  token: string
  password: string
}): Promise<MessageResponse> => {
  const response = await fetch(`${API_URL}/password-reset/confirm`, {
    method: 'POST',
    body: new URLSearchParams(body),
  })

  if (!response.ok) {
    const { message = '' } = (await response.json().catch(() => ({}))) as Partial<MessageResponse>
    throw new PasswordResetConfirmError(response.status, message)
  }

  return response.json()
}

const PasswordResetConfirm = () => {
  const { token } = useSearch({ from: '/reset-password' })
  const [password, setPassword] = useState('')
  const [error, setError] = useState('')

  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const confirmMutation = useMutation({
    mutationFn: confirmPasswordReset,
    onSuccess: async () => {
      // user is signed out everywhere by the server, remove cached user data
      queryClient.removeQueries({ queryKey: ['me'] })
      await navigate({ to: '/sign-in' })
    },
    onError: (err) => {
      if (err instanceof PasswordResetConfirmError) {
        // 400 = bad/expired/used token, or a password that breaks the rules.
        setError(
          err.status === 400 && err.message
            ? err.message
            : 'Something went wrong. Please try again.',
        )
      } else {
        setError('Could not reach the server. Please try again.')
      }
    },
  })

  const handleSubmit = React.useCallback(
    (e: React.SubmitEvent<HTMLFormElement>) => {
      e.preventDefault()
      if (!password) {
        setError('Please fill in your new password.')
        return
      }
      setError('')
      confirmMutation.mutate({ token, password })
    },
    [password, token, confirmMutation],
  )

  const handlePasswordChange = React.useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
    setPassword(e.target.value)
  }, [])

  // Opened without a token (e.g. the link got cut off): nothing to submit,
  // so point the user at requesting a new link instead.
  if (!token) {
    return (
      <div>
        <h2>Reset Password</h2>
        <p>This password reset link is invalid. Please request a new one.</p>
        <Link to="/forgot-password">Request a new link</Link>
      </div>
    )
  }

  return (
    <div>
      <form onSubmit={handleSubmit}>
        <h2>Choose a new password</h2>

        {error && <p>{error}</p>}

        <div>
          <label htmlFor="password">New Password</label>
          <input
            type="password"
            id="password"
            value={password}
            onChange={handlePasswordChange}
            placeholder="Enter your new password"
            autoComplete="new-password"
          />
        </div>

        <button type="submit" disabled={confirmMutation.isPending}>
          {confirmMutation.isPending ? 'Saving…' : 'Reset Password'}
        </button>
      </form>
    </div>
  )
}

export { PasswordResetConfirm }
