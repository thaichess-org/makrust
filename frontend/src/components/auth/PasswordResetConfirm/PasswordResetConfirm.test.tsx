import { beforeEach, describe, expect, it, vi } from 'vitest'
import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { HttpResponse, http } from 'msw'

import { API_URL } from '../../../lib/api'
import { passwordResetDoneMessage, testUser } from '../../../test/mocks/handlers'
import { server } from '../../../test/mocks/server'
import { renderWithProviders } from '../../../test/renderWithProviders'
import { PasswordResetConfirm } from './PasswordResetConfirm'

const mockNavigate = vi.fn()
// What `useSearch` returns; each test can change the token.
const mockSearch = { token: 'a-valid-token' }

vi.mock('@tanstack/react-router', () => ({
  useNavigate: () => mockNavigate,
  useSearch: () => mockSearch,
  // A plain <a> stands in for the router's Link, so tests don't need a router.
  Link: ({ to, children }: { to: string; children: React.ReactNode }) => (
    <a href={to}>{children}</a>
  ),
}))

beforeEach(() => {
  mockNavigate.mockClear()
  mockSearch.token = 'a-valid-token'
})

const invalidTokenMessage =
  'This password reset link is invalid or has expired. Please request a new one.'

const fillAndSubmit = async (user: ReturnType<typeof userEvent.setup>) => {
  await user.type(screen.getByLabelText('New Password'), 'brandNewPassword456')
  await user.click(screen.getByRole('button', { name: 'Reset Password' }))
}

describe('PasswordResetConfirm', () => {
  it('renders the new password field', () => {
    renderWithProviders(<PasswordResetConfirm />)

    expect(screen.getByLabelText('New Password')).toBeInTheDocument()
  })

  it('shows an invalid link message with a way to request a new one when there is no token', () => {
    mockSearch.token = ''
    renderWithProviders(<PasswordResetConfirm />)

    expect(
      screen.getByText('This password reset link is invalid. Please request a new one.'),
    ).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Request a new link' })).toHaveAttribute(
      'href',
      '/forgot-password',
    )
    expect(screen.queryByLabelText('New Password')).not.toBeInTheDocument()
  })

  it('shows a validation error and does not submit when the password is empty', async () => {
    const user = userEvent.setup()
    renderWithProviders(<PasswordResetConfirm />)

    await user.click(screen.getByRole('button', { name: 'Reset Password' }))

    expect(await screen.findByText('Please fill in your new password.')).toBeInTheDocument()
    expect(mockNavigate).not.toHaveBeenCalled()
  })

  it('sends the token and new password to the server', async () => {
    let sentBody: URLSearchParams | undefined
    server.use(
      http.post(`${API_URL}/password-reset/confirm`, async ({ request }) => {
        sentBody = new URLSearchParams(await request.text())
        return HttpResponse.json({ message: passwordResetDoneMessage })
      }),
    )
    const user = userEvent.setup()
    renderWithProviders(<PasswordResetConfirm />)

    await fillAndSubmit(user)

    await waitFor(() => expect(mockNavigate).toHaveBeenCalled())
    expect(sentBody?.get('token')).toBe('a-valid-token')
    expect(sentBody?.get('password')).toBe('brandNewPassword456')
  })

  it('disables the submit button while the request is pending', async () => {
    server.use(
      http.post(`${API_URL}/password-reset/confirm`, async () => {
        await new Promise((resolve) => setTimeout(resolve, 50))
        return HttpResponse.json({ message: passwordResetDoneMessage })
      }),
    )
    const user = userEvent.setup()
    renderWithProviders(<PasswordResetConfirm />)

    await fillAndSubmit(user)

    expect(await screen.findByRole('button', { name: 'Saving…' })).toBeDisabled()
    await waitFor(() => expect(mockNavigate).toHaveBeenCalled())
  })

  it('clears the cached user and navigates to sign in on success', async () => {
    const user = userEvent.setup()
    const { queryClient } = renderWithProviders(<PasswordResetConfirm />)
    // pretend a user was signed in before the reset
    queryClient.setQueryData(['me'], testUser)

    await fillAndSubmit(user)

    await waitFor(() => expect(mockNavigate).toHaveBeenCalledWith({ to: '/sign-in' }))
    expect(queryClient.getQueryData(['me'])).toBeUndefined()
  })

  it('shows the server message on a 400', async () => {
    server.use(
      http.post(`${API_URL}/password-reset/confirm`, () =>
        HttpResponse.json({ error: 'token', message: invalidTokenMessage }, { status: 400 }),
      ),
    )
    const user = userEvent.setup()
    renderWithProviders(<PasswordResetConfirm />)

    await fillAndSubmit(user)

    expect(await screen.findByText(invalidTokenMessage)).toBeInTheDocument()
    expect(mockNavigate).not.toHaveBeenCalled()
  })

  it('shows a generic message for unexpected server errors', async () => {
    server.use(
      http.post(`${API_URL}/password-reset/confirm`, () =>
        HttpResponse.json({ error: 'server', message: 'boom' }, { status: 500 }),
      ),
    )
    const user = userEvent.setup()
    renderWithProviders(<PasswordResetConfirm />)

    await fillAndSubmit(user)

    expect(await screen.findByText('Something went wrong. Please try again.')).toBeInTheDocument()
  })

  it('shows a network error message when the server is unreachable', async () => {
    server.use(http.post(`${API_URL}/password-reset/confirm`, () => HttpResponse.error()))
    const user = userEvent.setup()
    renderWithProviders(<PasswordResetConfirm />)

    await fillAndSubmit(user)

    expect(
      await screen.findByText('Could not reach the server. Please try again.'),
    ).toBeInTheDocument()
  })
})
