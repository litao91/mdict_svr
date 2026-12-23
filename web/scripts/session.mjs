// Exercise the same HttpOnly session as the UI, including for media requests.
// Keep the bearer token out of page headers, screenshots and storage files.
export async function signIn(context, base) {
  const token = process.env.MDICT_TOKEN
  if (!token) throw new Error('Set MDICT_TOKEN to a CLI-issued token for the test server.')
  const response = await context.request.post(new URL('/session', base).href, {
    headers: { Origin: new URL(base).origin, Authorization: 'Bearer ' + token },
    maxRedirects: 0,
  })
  if (response.status() !== 204) throw new Error('Test sign-in failed with HTTP ' + response.status())
}
