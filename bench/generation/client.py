import sys

import anthropic

DEFAULT_MODEL = "claude-opus-5-6"
PRICE_PER_MTOK = {DEFAULT_MODEL: (4.0, 20.0)}
ASSUMED_INPUT_TOKENS = 200
ASSUMED_OUTPUT_TOKENS = 800
MAX_TOKENS = 4000


def price_for(model):
    if model in PRICE_PER_MTOK:
        return PRICE_PER_MTOK[model]
    print(f"note: no price on file for {model!r}, estimating at {DEFAULT_MODEL} rates", file=sys.stderr)
    return PRICE_PER_MTOK[DEFAULT_MODEL]


def estimate_cost(n_requests, model, output_tokens=ASSUMED_OUTPUT_TOKENS):
    price_in, price_out = price_for(model)
    return n_requests * (ASSUMED_INPUT_TOKENS / 1e6 * price_in + output_tokens / 1e6 * price_out)


class AuthUnresolved(Exception):
    pass


def call_claude(client, model, prompt):
    try:
        # model rejects disabled thinking; use low effort
        response = client.beta.messages.create(
            model=model,
            max_tokens=MAX_TOKENS,
            output_config={"effort": "low"},
            betas=["server-side-fallback-2026-07-01"],
            fallbacks="default",
            messages=[{"role": "user", "content": prompt}],
        )
    except anthropic.BadRequestError as e:
        return {"error": f"bad request: {e.message}"}
    except anthropic.AuthenticationError as e:
        raise AuthUnresolved(str(e)) from None
    except TypeError as e:
        # SDK message string may change upstream
        if "authentication method" not in str(e):
            raise
        raise AuthUnresolved(str(e)) from None
    except anthropic.PermissionDeniedError as e:
        return {"error": f"permission denied: {e.message}"}
    except anthropic.NotFoundError as e:
        return {"error": f"model not found: {e.message}"}
    except anthropic.RateLimitError as e:
        return {"error": f"rate limited: {e.message}"}
    except anthropic.APIStatusError as e:
        return {"error": f"api error {e.status_code}: {e.message}"}
    except anthropic.APIConnectionError as e:
        return {"error": f"connection error: {e}"}
    text = "".join(block.text for block in response.content if block.type == "text")
    usage = getattr(response, "usage", None)
    return {
        "stop_reason": response.stop_reason,
        "text": text,
        "served_by": response.model,
        "input_tokens": getattr(usage, "input_tokens", None),
        "output_tokens": getattr(usage, "output_tokens", None),
    }


AUTH_HELP = "no Anthropic credentials found -- run `ant auth login` or export ANTHROPIC_API_KEY"
