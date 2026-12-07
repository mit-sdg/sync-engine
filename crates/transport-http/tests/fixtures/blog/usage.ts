import { createClient } from "./client";
import type { AccountingUsersId, Millis, PostingPostsId, Requests } from "./client";

export async function check(user: AccountingUsersId, post: PostingPostsId) {
  const client = createClient();
  await client.requests.beginSession({ subject: user });
  await client.requests.readPost({ post });
  await client.requests.readPost({ post, requester: null });
  await client.requests.feed({});
  await client.call("readPost", { post, requester: user });

  // @ts-expect-error A user identity cannot stand in for a post.
  await client.requests.readPost({ post: user });
  // @ts-expect-error The transport gets the token from the cookie.
  await client.requests["/posts/publish"]({ post, token: [] });
  // @ts-expect-error Calling by address also rejects a token in the input.
  await client.call("/posts/publish", { post, token: [] });
  // @ts-expect-error The post is required.
  await client.call("readPost", {});
  // @ts-expect-error The defaulted size can be omitted, but cannot be null.
  await client.requests.feed({ size: null });
  // @ts-expect-error With exact optional properties, undefined cannot be sent explicitly.
  await client.requests.readPost({ post, requester: undefined });
  // @ts-expect-error An address union does not make its inputs interchangeable.
  await client.call(Math.random() > 0.5 ? "register" : "readPost", { post });

  const login = await client.requests.beginSession({ subject: user });
  if (login.ok) {
    const active: boolean = login.value.active;
    void active;
    // @ts-expect-error The server moved the expiry and token into the cookie.
    void login.value.expiresAt;
    // @ts-expect-error The server moved the expiry and token into the cookie.
    void login.value.token;
  }

  const read = await client.call("readPost", { post });
  if (read.ok) {
    const author: AccountingUsersId | null = read.value.author;
    void author;
  } else {
    const code: typeof read.error = "PostMissing";
    void code;
    // @ts-expect-error Error codes are specific to this request.
    const unrelated: typeof read.error = "CategoryMissing";
    void unrelated;
  }

  const published = await client.requests["/posts/publish"]({ post });
  if (published.ok) {
    const time: Millis = published.value.publishedAt;
    void time;
  }
}

export type ReadPostError = Requests["readPost"]["error"];
export const postMissing: ReadPostError = "PostMissing";
// @ts-expect-error An undeclared error code is not an application error.
export const misspelled: ReadPostError = "PostsMissing";
