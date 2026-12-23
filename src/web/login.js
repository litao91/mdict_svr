const token = document.querySelector('#token');
const message = document.querySelector('#message');
const reveal = document.querySelector('#reveal');
const submit = document.querySelector('button[type=submit]');

reveal.onclick = () => {
  const hidden = token.type === 'password';
  token.type = hidden ? 'text' : 'password';
  reveal.setAttribute('aria-label', hidden ? 'Hide token' : 'Show token');
  token.focus();
};
token.oninput = () => {
  message.textContent = '';
  token.removeAttribute('aria-invalid');
};

document.querySelector('#login').onsubmit = async event => {
  event.preventDefault();
  if (!window.isSecureContext) {
    message.textContent = 'Open this page over HTTPS or localhost to sign in.';
    return;
  }
  submit.disabled = true;
  try {
    const response = await fetch('/session', {
      method: 'POST',
      headers: {Authorization: 'Bearer ' + token.value.trim()},
    });
    if (response.status === 401) {
      message.textContent = 'Invalid token. Check it and try again.';
      token.setAttribute('aria-invalid', 'true');
      token.select();
    } else if (response.ok) {
      token.value = '';
      if ((await fetch('/health')).ok) {
        location.replace('/');
        return;
      }
      message.textContent = 'Allow cookies for this site and try again.';
    } else {
      message.textContent = 'Sign-in is unavailable. Please try again.';
    }
  } catch {
    message.textContent = 'Could not sign in. Check your token and connection.';
  }
  submit.disabled = false;
};
