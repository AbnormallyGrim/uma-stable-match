// EmojiRatingScale component tests.

import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import EmojiRatingScale, { RATING_COLORS } from './EmojiRatingScale.svelte';

const options = ['Nope', 'Meh', 'Fine', 'Nice', 'Love it'].map((label, i) => ({
  label,
  color: RATING_COLORS[i]!,
}));

function setup(
  props: Partial<{ value: number | null; allowClear: boolean; disabled: boolean }> = {},
) {
  const onchange = vi.fn();
  render(EmojiRatingScale, {
    options,
    label: 'Rate it',
    placeholder: 'Tap a face',
    onchange,
    ...props,
  });
  return { onchange, faces: screen.getAllByRole('radio') };
}

describe('EmojiRatingScale', () => {
  it('is a named group of five faces with none picked', () => {
    const { faces } = setup();
    expect(screen.getByRole('radiogroup', { name: 'Rate it' })).toBeInTheDocument();
    expect(faces.map((face) => face.getAttribute('aria-label'))).toEqual([
      'Nope',
      'Meh',
      'Fine',
      'Nice',
      'Love it',
    ]);
    expect(faces.every((face) => face.getAttribute('aria-checked') === 'false')).toBe(true);
    expect(screen.getByText('Tap a face')).toBeInTheDocument();
  });

  it('picks a face and shows its label', async () => {
    const { onchange } = setup();
    await fireEvent.click(screen.getByLabelText('Nice'));
    expect(onchange).toHaveBeenCalledWith(4);
    expect(screen.getByLabelText('Nice')).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByText('Nice', { selector: 'span' })).toBeInTheDocument();
  });

  it('clears when the picked face is clicked again', async () => {
    const { onchange } = setup({ value: 2 });
    await fireEvent.click(screen.getByLabelText('Meh'));
    expect(onchange).toHaveBeenLastCalledWith(null);
  });

  it('keeps the pick without allowClear', async () => {
    const { onchange } = setup({ value: 2, allowClear: false });
    await fireEvent.click(screen.getByLabelText('Meh'));
    expect(onchange).toHaveBeenLastCalledWith(2);
  });

  it('has one tab stop: the picked face, or the first', () => {
    const { faces } = setup({ value: 3 });
    expect(faces.map((face) => face.tabIndex)).toEqual([-1, -1, 0, -1, -1]);
  });

  it('moves and picks with the arrow keys, Home and End', async () => {
    const { onchange, faces } = setup({ value: 3 });
    await fireEvent.keyDown(faces[2]!, { key: 'ArrowRight' });
    expect(onchange).toHaveBeenLastCalledWith(4);
    expect(document.activeElement).toBe(faces[3]);
    await fireEvent.keyDown(faces[3]!, { key: 'Home' });
    expect(onchange).toHaveBeenLastCalledWith(1);
    await fireEvent.keyDown(faces[0]!, { key: 'ArrowLeft' });
    expect(onchange).toHaveBeenLastCalledWith(1);
    await fireEvent.keyDown(faces[0]!, { key: 'End' });
    expect(onchange).toHaveBeenLastCalledWith(5);
  });

  it('does nothing when disabled', async () => {
    const { onchange } = setup({ disabled: true });
    await fireEvent.click(screen.getByLabelText('Fine'));
    expect(onchange).not.toHaveBeenCalled();
  });
});
