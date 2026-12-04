import cv2

FONT = cv2.FONT_HERSHEY_TRIPLEX


def label(img, text, org, scale=.4, color=(255, 255, 255)):
    '''Text on a black backing, so creatures passing underneath don't make it unreadable.'''
    (w, h), base = cv2.getTextSize(text, FONT, scale, 1)
    x, y = org
    cv2.rectangle(img, (x - 3, y - h - 3), (x + w + 3, y + base + 1), (0, 0, 0), -1)
    return cv2.putText(img=img, text=text, org=org, fontFace=FONT, fontScale=scale, thickness=1, color=color)
