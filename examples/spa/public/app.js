function render() {
  document.querySelector('#page').textContent = `Client-side route: ${location.pathname}`;
}
document.querySelector('nav').addEventListener('click', (event) => {
  const link = event.target.closest('a');
  if (!link || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  history.pushState(null, '', link.href);
  render();
});
window.addEventListener('popstate', render);
render();
fetch('/api/hello')
  .then((response) => {
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    return response.text();
  })
  .then((message) => { document.querySelector('#api').textContent = message; })
  .catch((error) => { document.querySelector('#api').textContent = error.message; });
