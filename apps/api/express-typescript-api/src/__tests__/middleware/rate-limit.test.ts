import express from 'express';
import { AddressInfo } from 'net';
import { Server } from 'http';
import { createRateLimiter } from '../../middleware/security';

describe('createRateLimiter', () => {
  let server: Server;
  let base: string;

  beforeAll((done) => {
    const app = express();
    app.use(createRateLimiter(2));
    app.get('/', (_req, res) => {
      res.json({ success: true });
    });
    server = app.listen(0, '127.0.0.1', () => {
      base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
      done();
    });
  });

  afterAll((done) => {
    server.close(done);
  });

  it('answers 429 in the error envelope once the budget is spent', async () => {
    expect((await fetch(base)).status).toBe(200);
    expect((await fetch(base)).status).toBe(200);

    const limited = await fetch(base);
    expect(limited.status).toBe(429);
    expect(limited.headers.get('retry-after')).toBeTruthy();
    expect(await limited.json()).toEqual({
      success: false,
      message: 'Too many requests, please try again later',
      error: { message: 'Too many requests, please try again later', code: 'too_many_requests' },
    });
  });

  it('ignores X-Forwarded-For unless the app trusts a proxy', async () => {
    const spoofed = await fetch(base, { headers: { 'X-Forwarded-For': '203.0.113.99' } });
    expect(spoofed.status).toBe(429);
  });
});
