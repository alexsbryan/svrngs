const form = document.querySelector('#speak');
const words = document.querySelector('#words');
const status = document.querySelector('#status');
const audio = document.querySelector('#audio');
const download = document.querySelector('#download');
const button = form.querySelector('button');
let current;

document.querySelector('#base-url').textContent = `${location.origin}/v1`;

async function listedModel() {
  const answer = await fetch('./v1/models');
  if (!answer.ok) throw new Error(`The model list answered ${answer.status}`);
  const models = (await answer.json()).data;
  if (!Array.isArray(models) || models.length !== 1 || typeof models[0].id !== 'string')
    throw new Error('This voice page needs one listed model');
  document.querySelector('#model-id').textContent = models[0].id;
  document.querySelector('#example').textContent = JSON.stringify({
    model: models[0].id,
    input: 'Hello from your group.',
    response_format: 'wav',
  });
  return models[0].id;
}

const model = listedModel();
model.catch((error) => {
  status.textContent = `Could not find the voice model: ${error.message}`;
});

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  button.disabled = true;
  status.textContent = 'Making audio…';
  audio.hidden = true;
  download.hidden = true;
  try {
    const id = await model;
    const answer = await fetch('./v1/audio/speech', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ model: id, input: words.value, response_format: 'wav' }),
    });
    if (!answer.ok) {
      const error = await answer.json().catch(() => null);
      throw new Error(
        error?.error?.message ?? error?.error ?? `The model answered ${answer.status}`,
      );
    }
    const blob = await answer.blob();
    if (!blob.type.startsWith('audio/')) throw new Error('The model returned no audio');
    if (current) URL.revokeObjectURL(current);
    current = URL.createObjectURL(blob);
    audio.src = current;
    download.href = current;
    audio.hidden = false;
    download.hidden = false;
    status.textContent = 'Ready to play.';
  } catch (error) {
    status.textContent = `Could not make audio: ${error.message}`;
  } finally {
    button.disabled = false;
  }
});
