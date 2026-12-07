<!--
  @component
  The feedback form in a dialog: a kind, a message, and a fresh human check on sending. General
  feedback also offers a rating from very dissatisfied to very satisfied, and then the message is
  optional. Signing in is optional; when someone is signed in, the form says their Discord name goes
  with it.
-->

<script lang="ts">
  import { account } from './account.svelte';
  import { ApiError } from './api';
  import {
    FEEDBACK_MAX,
    type FeedbackCategory,
    type FeedbackMessage,
    type FeedbackRating,
    sendFeedback,
  } from './feedback.svelte';
  import EmojiRatingScale, { RATING_COLORS } from './EmojiRatingScale.svelte';
  import { HumanCheck } from './human';
  import { t } from './i18n';
  import Modal from './Modal.svelte';

  interface Props {
    onclose: () => void;
    /** Replaceable in tests. */
    send?: (feedback: FeedbackMessage, response: string | null) => Promise<void>;
    /** Replaceable in tests. */
    humanResponse?: () => Promise<string | null>;
  }

  const human = new HumanCheck();
  let { onclose, send = sendFeedback, humanResponse = () => human.response() }: Props = $props();

  const categories: FeedbackCategory[] = ['bug', 'idea', 'feedback'];

  const ratingOptions = $derived(
    RATING_COLORS.map((color, i) => ({
      label: t(`feedback.rating${(i + 1) as FeedbackRating}`),
      color,
    })),
  );

  let category = $state<FeedbackCategory>('bug');
  let rating = $state<number | null>(null);
  let message = $state('');
  let website = $state('');
  let busy = $state(false);
  let sent = $state(false);
  let error = $state('');

  const left = $derived(FEEDBACK_MAX - message.length);
  // A rating counts only for general feedback, and there it can stand without a message.
  const rated = $derived(category === 'feedback' && rating !== null);
  const canSend = $derived((message.trim().length > 0 || rated) && left >= 0 && !busy);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!canSend) return;
    busy = true;
    error = '';
    try {
      const feedback: FeedbackMessage = { category, message: message.trim(), website };
      if (rated) feedback.rating = rating as FeedbackRating;
      await send(feedback, await humanResponse());
      sent = true;
    } catch (failure) {
      error = problem(failure);
    } finally {
      busy = false;
    }
  }

  function problem(failure: unknown): string {
    if (!(failure instanceof ApiError)) return t('feedback.failed');
    if (failure.kind === 'human-check' || failure.status === 403) return t('feedback.checkFailed');
    if (failure.status === 429) {
      if (failure.retryAfter === null) return t('feedback.busy');
      // The overall cap is short-lived compared with a visitor's hour.
      const minutes = Math.max(1, Math.ceil(failure.retryAfter / 60));
      return minutes >= 5 ? t('feedback.tooSoon', { minutes }) : t('feedback.busy');
    }
    return t('feedback.failed');
  }
</script>

<Modal id="feedback" title={t('feedback.title')} {onclose}>
  {#if sent}
    <div class="sent">
      <p role="status">{t('feedback.sent')}</p>
      <div class="actions">
        <button type="button" class="primary" onclick={onclose}>{t('modal.close')}</button>
      </div>
    </div>
  {:else}
    <form onsubmit={submit}>
      <p class="intro">{t('feedback.intro')}</p>

      <div class="kinds" role="group" aria-label={t('feedback.kind')}>
        {#each categories as kind (kind)}
          <button
            type="button"
            class="kind"
            class:chosen={category === kind}
            aria-pressed={category === kind}
            onclick={() => (category = kind)}
          >
            {t(`feedback.${kind}`)}
          </button>
        {/each}
      </div>

      <div class="field">
        <label class="label" for="feedback-message">
          {rated ? t('feedback.messageOptional') : t('feedback.message')}
        </label>
        <textarea
          id="feedback-message"
          rows="6"
          maxlength={FEEDBACK_MAX}
          placeholder={t('feedback.placeholder')}
          required={!rated}
          bind:value={message}></textarea>
        <small class="count">{t('feedback.left', { n: left })}</small>
      </div>

      {#if category === 'feedback'}
        <div class="rating">
          <span class="label" id="feedback-rating-label">{t('feedback.rating')}</span>
          <EmojiRatingScale
            labelledby="feedback-rating-label"
            options={ratingOptions}
            placeholder={t('feedback.ratingHint')}
            bind:value={rating}
          />
        </div>
      {/if}

      <!-- Hidden from people; bots that fill in every field give themselves away. -->
      <div class="trap" aria-hidden="true">
        <label>
          {t('feedback.website')}
          <input type="text" name="website" tabindex="-1" autocomplete="off" bind:value={website} />
        </label>
      </div>

      <p class="note">
        {#if account.current}
          {t('feedback.signedIn', { name: account.current.name ?? t('account.unnamed') })}
        {:else}
          {t('feedback.anonymous')}
        {/if}
        {t('feedback.limit')}
      </p>

      {#if error}
        <p class="problem" role="alert">{error}</p>
      {/if}

      <div class="actions">
        <button type="submit" class="primary" disabled={!canSend}>
          {busy ? t('feedback.sending') : t('feedback.send')}
        </button>
        <button type="button" onclick={onclose} disabled={busy}>{t('feedback.cancel')}</button>
      </div>
    </form>
  {/if}
</Modal>

<style>
  form,
  .sent {
    display: grid;
    gap: 16px;
  }

  .intro,
  .sent p,
  .note {
    margin: 0;
  }

  .note {
    color: var(--muted);
    font-size: 0.8125rem;
  }

  .label {
    display: block;
    margin-bottom: 6px;
    padding: 0;
    color: var(--text-2);
    font-size: 0.8125rem;
    font-weight: 600;
  }

  .kinds {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .kind.chosen,
  .kind.chosen:hover:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent);
  }

  .rating {
    display: grid;
    justify-items: center;
  }

  .rating .label {
    justify-self: start;
  }

  .field {
    display: grid;
    gap: 6px;
  }

  .field .label {
    margin-bottom: 0;
  }

  textarea {
    box-sizing: border-box;
    width: 100%;
    min-height: 120px;
    padding: 10px 12px;
    resize: vertical;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    color: var(--text);
    font: inherit;
    line-height: 1.5;
  }

  textarea:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .count {
    justify-self: end;
    color: var(--muted);
    font-size: 0.75rem;
  }

  .trap {
    position: absolute;
    left: -10000px;
    width: 1px;
    height: 1px;
    overflow: hidden;
  }

  .problem {
    margin: 0;
    color: var(--closed);
    font-size: 0.85rem;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
</style>
