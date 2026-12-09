import { Response } from 'express';
import { urlService } from '../services/url.service';
import { NotFoundError, UnauthorizedError } from '../types/errors';
import { Request } from '../types/express';

const requireUser = (req: Request): number => {
  if (!req.user?.userId) {
    throw new UnauthorizedError('Authentication required');
  }
  return req.user.userId;
};

/** A path id that is not a positive integer names no link. */
const parseId = (raw: string): number => {
  const id = Number(raw);
  if (!Number.isSafeInteger(id) || id < 1) {
    throw new NotFoundError('URL not found');
  }
  return id;
};

/** POST /urls/shorten: public, attributed to the caller when a token is sent. */
export const shortenUrl = async (req: Request, res: Response) => {
  const { original_url, title, short_code } = req.body;

  const url = await urlService.createUrl({
    original_url,
    title,
    short_code,
    owner_id: req.user?.userId,
  });

  res
    .status(201)
    .json({ success: true, message: 'URL created successfully', data: url });
};

/**
 * GET /urls/go/:shortCode
 *
 * 302 rather than 301: a permanent redirect is cached by the browser, after
 * which the click is never counted again and an edited link no longer takes
 * effect for anyone who followed it once.
 */
export const redirectToOriginal = async (req: Request, res: Response) => {
  const url = await urlService.resolveShortCode(String(req.params.shortCode));

  res.set('Cache-Control', 'no-store, max-age=0');
  res.set('Referrer-Policy', 'no-referrer');
  res.redirect(302, url.original_url);
};

export const getUserUrls = async (req: Request, res: Response) => {
  const urls = await urlService.getUserUrls(requireUser(req));
  res.json({ success: true, data: urls });
};

export const addUrl = async (req: Request, res: Response) => {
  const owner_id = requireUser(req);
  const { original_url, title, short_code } = req.body;

  const url = await urlService.createUrl({
    original_url,
    title,
    short_code,
    owner_id,
  });

  res
    .status(201)
    .json({ success: true, message: 'URL created successfully', data: url });
};

export const getUrlById = async (req: Request, res: Response) => {
  const url = await urlService.getUrlById(
    parseId(String(req.params.id)),
    requireUser(req)
  );
  res.json({ success: true, data: url });
};

export const updateUrl = async (req: Request, res: Response) => {
  const owner_id = requireUser(req);
  const { original_url, title, short_code } = req.body;

  const url = await urlService.updateUrl(
    parseId(String(req.params.id)),
    owner_id,
    {
      original_url,
      title,
      short_code,
    }
  );

  res.json({ success: true, data: url });
};

export const deleteUrl = async (req: Request, res: Response) => {
  await urlService.deleteUrl(parseId(String(req.params.id)), requireUser(req));
  res.json({ success: true, message: 'URL deleted successfully' });
};
