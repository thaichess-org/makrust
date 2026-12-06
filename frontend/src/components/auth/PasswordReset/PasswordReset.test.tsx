import { describe, expect, it } from 'vitest'
import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { HttpResponse, http } from 'msw'

import { API_URL } from '../../../lib/api'
import { passwordResetSentMessage } from '../../../test/mocks/handlers'
import { server } from '../../../test/mocks/server'
import { renderWithProviders } from '../../../test/renderWithProviders'
import { PasswordReset } from './PasswordReset'

const fillAndSubmit = async (user: ReturnType<typeof userEvent.setup>) => {
  await user.type(screen.getByLabelText('Email Address'), 'testuser@example.com')
  await user.click(screen.getByRole('button', { name: 'Send Reset Link' }))
}

describe('PasswordReset', () => {
  it('renders the email field', () => {
    renderWithProviders(<PasswordReset />)

    expect(screen.getByLabelText('Email Address')).toBeInTheDocument()
  })

  it('shows a validation error and does not submit when the email is empty', async () => {
    const user = userEvent.setup()
    renderWithProviders(<PasswordReset />)

    await user.click(screen.getByRole('button', { name: 'Send Reset Link' }))

    expect(await screen.findByText('Please fill in your email.')).toBeInTheDocument()
    // the form is still there, nothing was sent
    expect(screen.getByLabelText('Email Address')).toBeInTheDocument()
  })

  it('disables the submit button while the request is pending', async () => {
    server.use(
      http.post(`${API_URL}/password-reset`, async () => {
        await new Promise((resolve) => setTimeout(resolve, 50))
        return HttpResponse.json({ message: passwordResetSentMessage })
      }),
    )
    const user = userEvent.setup()
    renderWithProviders(<PasswordReset />)

    await fillAndSubmit(user)

    expect(await screen.findByRole('button', { name: 'Sending…' })).toBeDisabled()
    expect(await screen.findByText(passwordResetSentMessage)).toBeInTheDocument()
  })

  it('replaces the form with the server message on success', async () => {
    const user = userEvent.setup()
    renderWithProviders(<PasswordReset />)

    await fillAndSubmit(user)

    expect(await screen.findByText(passwordResetSentMessage)).toBeInTheDocument()
    expect(screen.queryByLabelText('Email Address')).not.toBeInTheDocument()
  })

  it('shows the server message on a 400', async () => {
    server.use(
      http.post(`${API_URL}/password-reset`, () =>
        HttpResponse.json(
          { error: 'email', message: 'Please use a valid email.' },
          { status: 400 },
        ),
      ),
    )
    const user = userEvent.setup()
    renderWithProviders(<PasswordReset />)

    await fillAndSubmit(user)

    expect(await screen.findByText('Please use a valid email.')).toBeInTheDocument()
  })

  it('shows a generic message for unexpected server errors', async () => {
    server.use(
      http.post(`${API_URL}/password-reset`, () =>
        HttpResponse.json({ error: 'server', message: 'boom' }, { status: 500 }),
      ),
    )
    const user = userEvent.setup()
    renderWithProviders(<PasswordReset />)

    await fillAndSubmit(user)

    expect(await screen.findByText('Something went wrong. Please try again.')).toBeInTheDocument()
  })

  it('shows a generic message when an error response is not JSON', async () => {
    server.use(
      http.post(`${API_URL}/password-reset`, () => new HttpResponse('nope', { status: 400 })),
    )
    const user = userEvent.setup()
    renderWithProviders(<PasswordReset />)

    await fillAndSubmit(user)

    expect(await screen.findByText('Something went wrong. Please try again.')).toBeInTheDocument()
  })

  it('shows a network error message when the server is unreachable', async () => {
    server.use(http.post(`${API_URL}/password-reset`, () => HttpResponse.error()))
    const user = userEvent.setup()
    renderWithProviders(<PasswordReset />)

    await fillAndSubmit(user)

    expect(
      await screen.findByText('Could not reach the server. Please try again.'),
    ).toBeInTheDocument()
  })
})
