---
layout: default
title: Web Backend
---

## WebBackend

The `WebBackend` class is a specialised backend for handling web requests and responses. It extends the functionality of
a generic backend to cater specifically to web applications.

The Web actor stores response cookies in an in-memory jar and sends applicable cookies on later requests,
including redirects. Cookies follow their domain, path, expiry and Secure restrictions. Each scenario has
its own jar; cookies received in `background` are not inherited by scenarios.
The underlying HTTP client does not check the public suffix list, so avoid mixing requests to
untrusted sites and unrelated domains in the same scenario.

Redirects are followed by default. Use `Web follow_redirects false` before a request to inspect its original
response, and `Web follow_redirects true` to restore the default. Response-header conditions inspect the
last response, including a redirect when following is disabled. Header names are case-insensitive; a
condition succeeds if any individual value matches. Redirect settings apply within the current scenario;
settings changed in `background` are not inherited.
Use `Web http_head "<url>"` when the endpoint should be queried with HEAD instead of GET.

```choreo
test login "Inspect the login redirect" {
    given: Test can_start
    when:
        Web follow_redirects false
        Web http_post "https://example.com/login" with_body "user=alice"
    then:
        Web response_status_is 302
        Web response_header_equals "Location" "/home"
        Web response_header_contains "Set-Cookie" "session="
}
```

`Web clear_cookies` clears the jar and manually set cookies. The existing `Web set_cookie` and
`Web clear_cookie` commands manipulate the explicit `Cookie` request header, not individual jar entries.
An explicit Cookie header overrides the jar for that request and is removed when following a redirect.
Manually set cookies are not restricted to a domain or path. `Web clear_headers` does not clear the jar.
Secure cookies can also be sent to loopback HTTP URLs, which the cookie library treats as secure.