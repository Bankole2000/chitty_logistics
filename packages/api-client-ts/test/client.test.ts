import { describe, expect, expectTypeOf, it } from "vitest";
import {
  ApiError,
  createApiClient,
  REQUEST_ID_HEADER,
  toApiError,
  UNEXPECTED_RESPONSE,
  unwrap,
  type components,
} from "../src/index";

type Health = components["schemas"]["Health"];
type ErrorBody = components["schemas"]["ErrorBody"];

const BASE_URL = "http://api.test";

/** A fetch mock that records each request and answers with `respond`. */
function mockFetch(respond: (request: Request) => Response) {
  const requests: Request[] = [];
  const fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    const request = input instanceof Request ? input : new Request(input, init);
    requests.push(request);
    return respond(request);
  };
  return { fetch: fetch as typeof globalThis.fetch, requests };
}

function json(status: number, body: unknown, headers: Record<string, string> = {}) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", ...headers },
  });
}

const notFound = {
  error: {
    code: "not_found",
    message: "The requested resource was not found.",
    request_id: "req-404",
    details: null,
  },
};

describe("createApiClient", () => {
  it("returns typed data from GET /health", async () => {
    const { fetch, requests } = mockFetch(() => json(200, { status: "ok", database: "ok" }));
    const client = createApiClient({ baseUrl: BASE_URL, fetch });

    const { data, error } = await client.GET("/health");

    expect(error).toBeUndefined();
    expect(data).toEqual({ status: "ok", database: "ok" });
    expectTypeOf(data).toEqualTypeOf<Health | undefined>();
    expect(requests[0]?.url).toBe(`${BASE_URL}/health`);
  });

  it("unwrap returns the data of a successful call", async () => {
    const { fetch } = mockFetch(() => json(200, { status: "ok", database: "ok" }));
    const client = createApiClient({ baseUrl: BASE_URL, fetch });

    const health = await unwrap(client.GET("/health"));

    expectTypeOf(health).toEqualTypeOf<Health>();
    expect(health.status).toBe("ok");
  });

  it("sends a generated x-request-id with every request", async () => {
    const { fetch, requests } = mockFetch(() => json(200, { status: "ok", database: "ok" }));
    let n = 0;
    const client = createApiClient({ baseUrl: BASE_URL, fetch, requestId: () => `req-${++n}` });

    await client.GET("/health");
    await client.GET("/health");

    expect(requests.map((r) => r.headers.get(REQUEST_ID_HEADER))).toEqual(["req-1", "req-2"]);
  });

  it("defaults the x-request-id to a UUID and keeps one the caller set", async () => {
    const { fetch, requests } = mockFetch(() => json(200, { status: "ok", database: "ok" }));
    const client = createApiClient({ baseUrl: BASE_URL, fetch });

    await client.GET("/health");
    await client.GET("/health", { headers: { [REQUEST_ID_HEADER]: "mine" } });

    expect(requests[0]?.headers.get(REQUEST_ID_HEADER)).toMatch(
      /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/,
    );
    expect(requests[1]?.headers.get(REQUEST_ID_HEADER)).toBe("mine");
  });

  it("returns the standard error body as a typed error", async () => {
    const { fetch } = mockFetch(() => json(404, notFound));
    const client = createApiClient({ baseUrl: BASE_URL, fetch });

    const { data, error, response } = await client.GET("/staff/{id}", {
      params: { path: { id: "00000000-0000-0000-0000-000000000000" } },
    });

    expect(data).toBeUndefined();
    expect(error?.error.code).toBe("not_found");
    // openapi-fetch maps response types through `Readable<…>`, so compare by shape: each
    // type is assignable to the other.
    expectTypeOf(error).toExtend<ErrorBody | undefined>();
    expectTypeOf<ErrorBody>().toExtend<NonNullable<typeof error>>();

    const apiError = toApiError(error, response);
    expect(apiError).toBeInstanceOf(ApiError);
    expect(apiError).toMatchObject({
      status: 404,
      code: "not_found",
      message: "The requested resource was not found.",
      requestId: "req-404",
      details: null,
    });
  });

  it("unwrap throws an ApiError for the standard error body", async () => {
    const { fetch } = mockFetch(() => json(404, notFound));
    const client = createApiClient({ baseUrl: BASE_URL, fetch });

    const call = unwrap(
      client.GET("/staff/{id}", {
        params: { path: { id: "00000000-0000-0000-0000-000000000000" } },
      }),
    );

    await expect(call).rejects.toBeInstanceOf(ApiError);
    await expect(call).rejects.toMatchObject({ status: 404, code: "not_found" });
  });

  it("turns a non-standard error response into unexpected_response", async () => {
    const { fetch } = mockFetch(
      () =>
        new Response("<html>Bad gateway</html>", {
          status: 502,
          headers: { "content-type": "text/html", [REQUEST_ID_HEADER]: "req-502" },
        }),
    );
    const client = createApiClient({ baseUrl: BASE_URL, fetch });

    const call = unwrap(client.GET("/health"));

    await expect(call).rejects.toMatchObject({
      status: 502,
      code: UNEXPECTED_RESPONSE,
      requestId: "req-502",
    });
  });
});
