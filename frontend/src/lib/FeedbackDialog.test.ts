// FeedbackDialog component tests.

import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { account } from './account.svelte';
import { ApiError } from './api';
import FeedbackDialog from './FeedbackDialog.svelte';
import type { FeedbackMessage } from './feedback.svelte';

function setup(send = vi.fn<(f: FeedbackMessage, r: string | null) => Promise<void>>()) {
  const onclose = vi.fn();
  const humanResponse = vi.fn(() => Promise.resolve('made-up-response'));
  render(FeedbackDialog, { onclose, send, humanResponse });
  return { send, onclose, humanResponse };
}

async function write(text: string) {
  await fireEvent.input(screen.getByLabelText('Your message'), { target: { value: text } });
}

describe('FeedbackDialog', () => {
  afterEach(() => {
    account.current = null;
  });

  it('sends the kind, the trimmed message and a fresh check response', async () => {
    const { send, humanResponse } = setup();
    await fireEvent.click(screen.getByRole('button', { name: 'Idea' }));
    await write('  More filters, please.  ');
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    await screen.findByText('Thanks! Your feedback was sent.');
    expect(humanResponse).toHaveBeenCalledOnce();
    expect(send).toHaveBeenCalledWith(
      { category: 'idea', message: 'More filters, please.', website: '' },
      'made-up-response',
    );
  });

  it('can’t send an empty message', async () => {
    setup();
    expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled();
    await write('   ');
    expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled();
  });

  it('counts the characters left', async () => {
    setup();
    await write('hello');
    expect(screen.getByText('1495 characters left')).toBeInTheDocument();
  });

  it('says a signed-in person’s Discord name goes with the message', () => {
    account.current = { discordId: '1', name: 'MadeUpName', avatar: null };
    setup();
    expect(screen.getByText(/Signed in as MadeUpName/)).toBeInTheDocument();
  });

  it('says an anonymous message goes without a name', () => {
    setup();
    expect(screen.getByText(/Sent without your name/)).toBeInTheDocument();
  });

  it('explains the hourly limit', async () => {
    const send = vi.fn(() => Promise.reject(new ApiError('http', 'too many', 429, 1800)));
    setup(send);
    await write('again');
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Try again in 30 minutes.');
  });

  it('explains a short wait as everyone sending at once', async () => {
    const send = vi.fn(() => Promise.reject(new ApiError('http', 'too many', 429, 120)));
    setup(send);
    await write('again');
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('A lot of feedback');
  });

  it('keeps the message after a failure so it can be sent again', async () => {
    const send = vi.fn(() => Promise.reject(new ApiError('http', 'down', 502)));
    setup(send);
    await write('keep me');
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('We couldn’t send it.');
    expect(screen.getByLabelText('Your message')).toHaveValue('keep me');
  });

  it('reports a failed human check', async () => {
    const send = vi.fn(() => Promise.reject(new ApiError('http', 'failed', 403)));
    setup(send);
    await write('x');
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('failed'));
  });

  it('hides the trap field from people', () => {
    setup();
    const trap = document.querySelector<HTMLInputElement>('input[name="website"]');
    expect(trap).not.toBeNull();
    expect(trap?.tabIndex).toBe(-1);
    expect(trap?.closest('[aria-hidden="true"]')).not.toBeNull();
  });

  it('offers a rating only for general feedback', async () => {
    setup();
    expect(screen.queryByRole('radiogroup', { name: 'How was your experience?' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Feedback' }));
    const faces = screen.getByRole('radiogroup', { name: 'How was your experience?' });
    expect(within(faces).getAllByRole('radio')).toHaveLength(5);
    expect(screen.getByLabelText('Very dissatisfied')).toBeInTheDocument();
    expect(screen.getByLabelText('Very satisfied')).toBeInTheDocument();
  });

  it('sends a rating on its own', async () => {
    const { send } = setup();
    await fireEvent.click(screen.getByRole('button', { name: 'Feedback' }));
    expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled();
    await fireEvent.click(screen.getByLabelText('Satisfied'));
    expect(screen.getByLabelText('Your message (optional)')).not.toBeRequired();
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    await screen.findByText('Thanks! Your feedback was sent.');
    expect(send).toHaveBeenCalledWith(
      { category: 'feedback', message: '', website: '', rating: 4 },
      'made-up-response',
    );
  });

  it('drops the rating when switching to another kind', async () => {
    const { send } = setup();
    await fireEvent.click(screen.getByRole('button', { name: 'Feedback' }));
    await fireEvent.click(screen.getByLabelText('Very dissatisfied'));
    await fireEvent.click(screen.getByRole('button', { name: 'Bug' }));
    expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled();
    await write('It broke.');
    await fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    await screen.findByText('Thanks! Your feedback was sent.');
    expect(send).toHaveBeenCalledWith(
      { category: 'bug', message: 'It broke.', website: '' },
      'made-up-response',
    );
  });

  it('picks the kind with buttons, Bug first', async () => {
    setup();
    const kinds = screen.getByRole('group', { name: 'Kind of feedback' });
    const buttons = within(kinds).getAllByRole('button');
    expect(buttons.map((b) => b.textContent?.trim())).toEqual(['Bug', 'Idea', 'Feedback']);
    expect(buttons[0]).toHaveAttribute('aria-pressed', 'true');
    await fireEvent.click(buttons[2]!);
    expect(buttons[0]).toHaveAttribute('aria-pressed', 'false');
    expect(buttons[2]).toHaveAttribute('aria-pressed', 'true');
    expect(screen.queryByText('Kind of feedback')).toBeNull();
  });

  it('puts the rating below the message', async () => {
    setup();
    await fireEvent.click(screen.getByRole('button', { name: 'Feedback' }));
    const message = screen.getByRole('textbox');
    const rating = screen.getByRole('radiogroup');
    expect(message.compareDocumentPosition(rating) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(message).toHaveAttribute('placeholder', 'Drop us your feedback or suggestions');
  });
});
