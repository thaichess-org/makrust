import React, { useState } from 'react'
import { useMutation } from '@tanstack/react-query'

import type { MessageResponse } from '../../../lib/types'
import { API_URL } from '../../../lib/api'

class PasswordResetRequestError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(`Password reset request failed with status ${status}`)
    this.status = status
    this.message = message
  }
}

const requestPasswordReset = async (body: { email: string }): Promise<MessageResponse> => {
  const response = await fetch(`${API_URL}/password-reset`, {
    method: 'POST',
    body: new URLSearchParams(body),
  })

  if (!response.ok) {
    const { message = '' } = (await response.json().catch(() => ({}))) as Partial<MessageResponse>
    throw new PasswordResetRequestError(response.status, message)
  }

  return response.json()
}

const PasswordReset = () => {
  const [email, setEmail] = useState('')
  const [error, setError] = useState('')

  const passwordResetMutation = useMutation({
    mutationFn: requestPasswordReset,
    onError: (err) => {
      if (err instanceof PasswordResetRequestError) {
        // 400 = malformed email. Rate-limited accounts get the normal 200 on
        // purpose, so there's no separate status for them here.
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
      if (!email) {
        setError('Please fill in your email.')
        return
      }
      setError('')
      passwordResetMutation.mutate({ email })
    },
    [email, passwordResetMutation],
  )

  const handleEmailChange = React.useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
    setEmail(e.target.value)
  }, [])

  if (passwordResetMutation.isSuccess) {
    return (
      <div>
        <h2>Check your email</h2>
        <p>{passwordResetMutation.data.message}</p>
      </div>
    )
  }

  return (
    <div>
      <form onSubmit={handleSubmit}>
        <h2>Reset Password</h2>

        {error && <p>{error}</p>}

        <div>
          <label htmlFor="email">Email Address</label>
          <input
            type="email"
            id="email"
            value={email}
            onChange={handleEmailChange}
            placeholder="Enter your email"
            autoComplete="email"
          />
        </div>

        <button type="submit" disabled={passwordResetMutation.isPending}>
          {passwordResetMutation.isPending ? 'Sending…' : 'Send Reset Link'}
        </button>
      </form>
    </div>
  )
}

export { PasswordReset }
